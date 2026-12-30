use crate::{models::{self,Result},subtitles,diarization};
use serde_json::Value;
use std::{ffi::OsStr,io::Read,path::{Path,PathBuf},process::{Child,Command,Stdio},sync::{Arc,atomic::AtomicBool,mpsc::Sender}};
use tinyasr::{Files,Models,Transcription,Word,lid};
use tinytranslate::{SharedCore,Translator,TranslateOptions};

#[derive(Clone,Debug)]
pub struct Track {pub label:String,pub language:String}
#[derive(Clone,Debug)]
pub struct Video {pub duration:f32,pub tracks:Vec<Track>}
#[derive(Clone,Debug)]
pub struct Job {pub id:usize,pub file:PathBuf,pub video:Video,pub track:usize,pub lang:String}
#[derive(Clone)]
pub struct Settings{pub models:PathBuf,pub threads:usize,pub formats:Vec<String>,pub informal:bool,pub languages:Vec<String>,pub keep_original:bool,pub separate_speakers:bool,pub expected_speakers:usize,pub speaker_sensitivity:usize}
#[derive(Clone,Debug)]
pub enum Event{
    Job{ id:usize,stage:&'static str,progress:f32,detail:String,outputs:Option<Vec<PathBuf>> },
    Model{progress:f32,detail:String},
    Complete,
}
fn job(tx:&Sender<Event>,id:usize,stage:&'static str,progress:f32,detail:impl Into<String>,outputs:Option<Vec<PathBuf>>){
    let _=tx.send(Event::Job{id,stage,progress,detail:detail.into(),outputs});
}
pub fn command(program:&str)->Command{
    let mut c=Command::new(program);
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x08000000); }
    c
}
fn media_command(program:&str)->Command{
    // Respect user PATH; also support portable ffmpeg binaries next to TinySubtitle.exe.
    let exe=std::env::current_exe().ok().and_then(|p|p.parent().map(|d|d.join(format!("{program}.exe"))));
    let mut c=if let Some(p)=exe.filter(|p|p.is_file()){Command::new(p)}else{Command::new(program)};
    #[cfg(windows)] { use std::os::windows::process::CommandExt; c.creation_flags(0x08000000); }
    c
}
pub fn ffmpeg_ready()->bool{
    ["ffmpeg","ffprobe"].into_iter().all(|p|media_command(p).arg("-version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s|s.success()).unwrap_or(false))
}
pub fn probe(path:&Path)->Result<Video>{
    let out=media_command("ffprobe").args(["-v","error","-show_format","-show_streams","-of","json"]).arg(path).output().map_err(|e|format!("FFprobe: {e}"))?;
    if !out.status.success(){return Err(format!("FFprobe: {}",String::from_utf8_lossy(&out.stderr)));}
    let data:Value=serde_json::from_slice(&out.stdout).map_err(|e|e.to_string())?;
    let duration=data["format"]["duration"].as_str().and_then(|x|x.parse::<f32>().ok()).filter(|x|x.is_finite()).unwrap_or(0.0);
    let tracks:Vec<_>=data["streams"].as_array().into_iter().flatten().filter(|s|s["codec_type"].as_str()==Some("audio")).enumerate().map(|(i,s)|{
        let lang=s["tags"]["language"].as_str().unwrap_or("unknown");
        let title=s["tags"]["title"].as_str().unwrap_or("");
        let codec=s["codec_name"].as_str().unwrap_or("");
        let channels=s["channels"].as_u64().unwrap_or(0);
        Track{label:format!("{}  ·  {}  {}  {}ch  {}",i+1,lang.to_uppercase(),codec,channels,title),language:lang.to_owned()}
    }).collect();
    if tracks.is_empty(){return Err("No audio tracks found".into());}
    Ok(Video{duration,tracks})
}
struct ChildGuard(Child);
impl Drop for ChildGuard{fn drop(&mut self){let _=self.0.kill();let _=self.0.wait();}}
fn audio(path:&Path,track:usize,seconds:Option<u32>,stop:&AtomicBool,mut chunk:impl FnMut(&[f32])->Result<()>)->Result<f32>{
    let mut cmd=media_command("ffmpeg");cmd.args(["-nostdin","-hide_banner","-loglevel","error","-i"]).arg(path).args(["-map",&format!("0:a:{track}")]);
    if let Some(s)=seconds{cmd.args(["-t",&s.to_string()]);}
    cmd.args(["-vn","-sn","-dn","-af","aresample=16000:async=1:first_pts=0","-ac","1","-ar","16000","-c:a","pcm_f32le","-f","f32le","pipe:1"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child=ChildGuard(cmd.spawn().map_err(|e|format!("FFmpeg: {e}"))?);
    let mut stdout=child.0.stdout.take().ok_or("FFmpeg audio pipe missing")?;
    let mut buf=[0u8;65536];let mut carry=Vec::<u8>::with_capacity(320000);let mut samples=0usize;
    loop{
        models::cancelled(stop)?;
        let n=stdout.read(&mut buf).map_err(|e|e.to_string())?;
        if n==0{break;}
        carry.extend_from_slice(&buf[..n]);
        while carry.len()>=320000{
            let pcm:Vec<_>=carry[..320000].chunks_exact(4).map(|x|f32::from_le_bytes([x[0],x[1],x[2],x[3]])).collect();samples+=pcm.len();chunk(&pcm)?;carry.drain(..320000);
            models::cancelled(stop)?;
        }
    }
    if carry.len()%4!=0{return Err("Incomplete PCM sample".into());}
    if !carry.is_empty(){let pcm:Vec<_>=carry.chunks_exact(4).map(|x|f32::from_le_bytes([x[0],x[1],x[2],x[3]])).collect();samples+=pcm.len();chunk(&pcm)?;}
    let status=child.0.wait().map_err(|e|e.to_string())?;
    if !status.success(){return Err(format!("FFmpeg exited with {status}"));}
    Ok(samples as f32/16000.0)
}
pub fn prepare(settings:Settings,stop:Arc<AtomicBool>,tx:Sender<Event>){
    let assets=models::assets_for(&settings.languages);let count=assets.len();let scale=if settings.separate_speakers{0.75}else{1.0};
    let result=(||->Result<()>{
        for(i,a)in assets.iter().enumerate(){
            let _=models::ensure(&settings.models,a,&stop,|p|{let _=tx.send(Event::Model{progress:scale*(i as f32+p)/count as f32,detail:format!("{} · {}/{}",a.name,i+1,count)});})?;
        }
        if settings.separate_speakers{
            diarization::prepare(&settings.models,&stop,|p,detail|{let _=tx.send(Event::Model{progress:scale+(1.-scale)*p,detail});})?;
        }
        Ok(())
    })();
    let _=tx.send(Event::Model{progress:if result.is_ok(){1.0}else{0.0},detail:result.map(|_|"Selected models verified".to_owned()).unwrap_or_else(|e|e)});
    let _=tx.send(Event::Complete);
}
pub fn run(jobs:Vec<Job>,settings:Settings,stop:Arc<AtomicBool>,tx:Sender<Event>){
    let mut asr:Option<(&str,Models)>=None;let mut lid_model:Option<lid::Model>=None;
    let mut core:Option<Arc<SharedCore>>=None;let mut translator:Option<(String,Translator)>=None;
    let mut vad:Vec<u8>=Vec::new();
    let root=&settings.models;
    let threads=settings.threads.max(1);
    for j in jobs{
        let mut outputs=Vec::new();
        let result=(||->Result<()>{
            models::cancelled(&stop)?;
            job(&tx,j.id,"Loading",0.01,"Loading native TinyASR",None);
            if vad.is_empty(){vad=models::unpack(root,"tinyasr","silero_vad.onnx",&stop)?;}
            let enabled:Vec<_>=settings.languages.iter().filter_map(|code|crate::catalog::language(code)).collect();
            if enabled.is_empty(){return Err("Enable a language in Manage languages.".into());}
            let spec=if j.lang=="auto"{
                if enabled.len()==1{enabled[0]}else{
                    job(&tx,j.id,"Detecting",0.03,"Identifying spoken language",None);
                    if lid_model.is_none(){
                        let bytes=models::unpack(root,"tinyasr","tinylid.bin",&stop)?;
                        let mut l=lid::Model::from_bytes(&bytes).map_err(str::to_owned)?;
                        l.set_vad(&vad).map_err(str::to_owned)?;l.set_threads(threads);lid_model=Some(l);
                    }
                    let mut sample=Vec::<f32>::new();
                    audio(&j.file,j.track,Some(90),&stop,|pcm|{sample.extend_from_slice(pcm);Ok(())})?;
                    let candidates:Vec<_>=enabled.iter().map(|l|l.asr_code).collect();
                    let (code,prob)=lid_model.as_ref().unwrap().detect(&sample,&candidates).ok_or("Language not detected. Choose the source language manually.")?;
                    if prob<0.55{return Err("Language uncertain. Choose the source language manually and retry.".into());}
                    enabled.iter().copied().find(|l|l.asr_code==code||l.code==code).ok_or("Detected language is not enabled. Choose it manually.")?
                }
            }else{
                enabled.iter().copied().find(|l|l.code==j.lang).ok_or("Source language is not enabled.")?
            };
            let lang=spec.code;
            if asr.as_ref().map(|(file,_)|*file!=spec.asr_file).unwrap_or(true){
                job(&tx,j.id,"Loading",0.04,format!("Loading {} model (download if needed)",spec.name),None);
                asr=None;
                let a=models::unpack(root,"tinyasr",spec.asr_file,&stop)?;
                let mut m=Models::load(Files{asr:&a,vad:&vad}).map_err(str::to_owned)?;
                m.set_threads(threads);asr=Some((spec.asr_file,m));
            }
            let mut stream=Transcription::new(&asr.as_ref().unwrap().1,spec.asr_code,4)?;
            let mut words:Vec<Word>=Vec::new();
            let speaker_dir=if settings.separate_speakers{
                job(&tx,j.id,"Loading",0.04,"Preparing local speaker models (~46 MB once)",None);
                diarization::prepare(root,&stop,|_,detail|{job(&tx,j.id,"Loading",0.04,detail,None);})?;
                Some(tempfile::tempdir().map_err(|e|e.to_string())?)
            }else{None};
            let mut speaker_pcm=if let Some(dir)=&speaker_dir{
                Some(std::fs::File::create(dir.path().join("audio.f32le")).map_err(|e|e.to_string())?)
            }else{None};
            let recognition_weight=if settings.separate_speakers{0.39}else{0.52};
            job(&tx,j.id,"Transcribing",0.05,format!("Recognizing {lang} speech"),None);
            let secs=audio(&j.file,j.track,None,&stop,|pcm|{
                if let Some(file)=speaker_pcm.as_mut(){diarization::write_pcm(file,pcm)?;}
                stream.push(pcm);
                for part in stream.by_ref(){models::cancelled(&stop)?;words.extend(part);}
                let pos=stream.position();let f=if j.video.duration>0.0{(pos/j.video.duration).clamp(0.,1.)}else{0.};
                job(&tx,j.id,"Transcribing",0.05+recognition_weight*f,format!("{:.0}s decoded · {} words",pos,words.len()),None);Ok(())
            })?;
            stream.finish();for part in stream.by_ref(){models::cancelled(&stop)?;words.extend(part);}
            drop(speaker_pcm);
            if words.is_empty(){return Err("No speech recognized. Check audio track and language.".into());}
            let speaker_segments=if let Some(dir)=&speaker_dir{
                job(&tx,j.id,"Speakers",0.46,"Analyzing who speaks when (local CPU; may take a few minutes)",None);
                let segments=diarization::analyze(root,&dir.path().join("audio.f32le"),&dir.path().join("turns.json"),threads,settings.expected_speakers,diarization::threshold_for(settings.speaker_sensitivity),&stop)?;
                if segments.is_empty(){return Err("No speaker turns detected. Check the audio track or disable separate speakers and retry.".into());}
                let speakers=segments.iter().map(|s|s.speaker).collect::<std::collections::HashSet<_>>().len();
                job(&tx,j.id,"Speakers",0.57,format!("{speakers} speakers · {} detected turns",segments.len()),None);
                segments
            }else{Vec::new()};
            drop(speaker_dir);
            let cues=subtitles::cues(&words,secs,&speaker_segments);
            if cues.is_empty(){return Err("No speech recognized. Check audio track and language.".into());}
            models::cancelled(&stop)?;
            if lang=="fa"{
                outputs.extend(subtitles::save(&j.file,"fa",&cues,&settings.formats)?);
                return Ok(());
            }
            outputs.extend(subtitles::save_original(&j.file,lang,&cues,&settings.formats,settings.keep_original)?);
            job(&tx,j.id,"Translating",0.59,"Preparing native TinyTranslate",Some(outputs.clone()));
            if core.is_none(){let bytes=models::unpack(root,"tinytranslate","core.ttpack",&stop)?;core=Some(Arc::new(SharedCore::from_bytes(&bytes)?));}
            if translator.as_ref().map(|(l,_)|l!=spec.tt_code).unwrap_or(true){
                let packs=[format!("{}.ttpack",spec.tt_code),format!("{}_in.ttpack",spec.tt_code),"fa.ttpack".into(),"fa_out.ttpack".into()];
                let mut data=Vec::new();for p in packs { data.push(models::unpack(root,"tinytranslate",&p,&stop)?); }
                let mut t=Translator::from_shared_and_bytes(core.as_ref().unwrap().clone(),&data[0],&data[1],&data[2],&data[3])?;
                t.set_threads(threads);translator=Some((spec.tt_code.to_owned(),t));
            }
            let t=&translator.as_ref().unwrap().1;let total=cues.len();let mut translated=Vec::with_capacity(total);
            for (i,cue) in cues.into_iter().enumerate(){
                models::cancelled(&stop)?;
                let s=t.translate_with_options(&cue.text,TranslateOptions{beam:4,ctrl_mask:if settings.informal{2}else{0},..Default::default()});
                let text=s.split_whitespace().collect::<Vec<_>>().join(" ").replace('ي',"ی").replace('ك',"ک");
                if text.is_empty(){return Err(format!("Empty translation at cue {}.",i+1));}
                translated.push(subtitles::Cue{text,..cue});
                job(&tx,j.id,"Translating",0.59+0.38*(i+1) as f32/total as f32,format!("{} / {} subtitle lines",i+1,total),None);
            }
            models::cancelled(&stop)?;job(&tx,j.id,"Saving",0.98,"Saving SRT / ASS",None);
            outputs.extend(subtitles::save(&j.file,"fa",&translated,&settings.formats)?);
            Ok(())
        })();
        match result{
            Ok(())=>job(&tx,j.id,"Done",1.0,"Subtitles saved next to the video",Some(outputs)),
            Err(e)=>job(&tx,j.id,if e=="Cancelled"{"Cancelled"}else{"Failed"},0.0,e,Some(outputs)),
        }
    }
    let _=tx.send(Event::Complete);
}
pub fn is_media(path:&Path)->bool{
    let ext=path.extension().and_then(OsStr::to_str).unwrap_or("").to_ascii_lowercase();
    matches!(ext.as_str(),"mkv"|"mp4"|"mov"|"avi"|"m4v"|"webm"|"ts"|"m2ts"|"mp3"|"wav"|"flac"|"m4a"|"aac"|"wmv"|"mpg"|"mpeg"|"ogg"|"opus")
}
