// Local, anonymous speaker diarization. Speaker IDs exist only for the current recording.
use crate::models::{self,Result};
use serde::{Serialize,Deserialize};
use sha2::{Digest,Sha256};
use sherpa_onnx::{FastClusteringConfig,OfflineSpeakerDiarization,OfflineSpeakerDiarizationConfig,OfflineSpeakerSegmentationModelConfig,OfflineSpeakerSegmentationPyannoteModelConfig,SpeakerEmbeddingExtractorConfig};
use std::{fs::{self,File},io::{Read,Write},path::{Path,PathBuf},process::{Child,Command,Stdio},sync::atomic::AtomicBool,time::Duration};

#[derive(Clone,Copy,Debug,Serialize,Deserialize)]
pub struct Segment {pub start:f32,pub end:f32,pub speaker:i32}

struct Model {name:&'static str,url:&'static str,sha256:&'static str,approx_bytes:u64}
const MODELS:[Model;2]=[
    Model{name:"pyannote-segmentation-3.0.onnx",url:"https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/9403a6902bb58e3d5ae8c7e77c3422de279db2e0/model.onnx",sha256:"220ad67ca923bef2fa91f2390c786097bf305bceb5e261d4af67b38e938e1079",approx_bytes:5_990_000},
    Model{name:"eres2net-base.onnx",url:"https://huggingface.co/csukuangfj/speaker-embedding-models/resolve/3b5eb92b942ace929e479b6987108d291438547f/3dspeaker_speech_eres2net_base_sv_zh-cn_3dspeaker_16k.onnx",sha256:"f1ee61be04000b50392a63442e5dd9feaea7e81dddd494d3647cf1c3d88a1498",approx_bytes:39_600_000},
];
fn path(root:&Path,m:&Model)->PathBuf{root.join("speakers").join(m.name)}
pub fn downloaded(root:&Path)->bool{
    MODELS.iter().all(|m|fs::metadata(path(root,m)).map(|v|v.is_file() && v.len().abs_diff(m.approx_bytes)<100_000).unwrap_or(false))
}
fn hash_file(p:&Path,stop:&AtomicBool)->Result<String>{
    let mut f=File::open(p).map_err(|e|e.to_string())?;
    let mut h=Sha256::new();let mut buf=[0u8;65536];
    loop{models::cancelled(stop)?;let n=f.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}h.update(&buf[..n]);}
    Ok(format!("{:x}",h.finalize()))
}
pub fn prepare(root:&Path,stop:&AtomicBool,mut progress:impl FnMut(f32,String))->Result<()>{
    let dir=root.join("speakers");fs::create_dir_all(&dir).map_err(|e|e.to_string())?;
    for (i,m) in MODELS.iter().enumerate(){
        models::cancelled(stop)?;
        let p=path(root,m);
        progress(i as f32/2.,format!("Checking {}",m.name));
        if p.is_file() && hash_file(&p,stop).is_ok_and(|h|h==m.sha256){continue;}
        models::cancelled(stop)?;
        let res=ureq::get(m.url).timeout(Duration::from_secs(300)).call().map_err(|e|format!("Speaker model download {}: {e}",m.name))?;
        let total=res.header("Content-Length").and_then(|s|s.parse::<u64>().ok()).unwrap_or(m.approx_bytes).max(1);
        let mut reader=res.into_reader();
        let mut tmp=tempfile::NamedTempFile::new_in(&dir).map_err(|e|e.to_string())?;
        let mut h=Sha256::new();let mut buf=[0u8;65536];let mut size=0u64;
        loop{
            models::cancelled(stop)?;
            let n=reader.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}
            size+=n as u64;if size>m.approx_bytes+1_000_000{return Err(format!("Unexpected size: {}",m.name));}
            h.update(&buf[..n]);tmp.write_all(&buf[..n]).map_err(|e|e.to_string())?;
            progress((i as f32+(size as f32/total as f32).min(1.))/2.,format!("Downloading {} · {:.1} MB",m.name,size as f64/1e6));
        }
        if format!("{:x}",h.finalize())!=m.sha256{return Err(format!("Speaker model checksum mismatch: {}",m.name));}
        tmp.persist(&p).map_err(|e|e.error.to_string())?;
    }
    progress(1.,"Speaker models verified".into());Ok(())
}
pub const DEFAULT_THRESHOLD:f32=0.65;
pub fn threshold_for(preset:usize)->f32{match preset{0=>0.5,2=>0.75,_=>DEFAULT_THRESHOLD}}
fn infer(root:&Path,pcm:&[f32],threads:usize,expected:usize,threshold:f32)->Result<Vec<Segment>>{
    if pcm.is_empty(){return Err("Empty audio for speaker detection.".into());}
    let threads=threads.clamp(1,32) as i32;
    let config=OfflineSpeakerDiarizationConfig{
        segmentation:OfflineSpeakerSegmentationModelConfig{
            pyannote:OfflineSpeakerSegmentationPyannoteModelConfig{
                model:Some(path(root,&MODELS[0]).to_string_lossy().into_owned()),
                window_shift_ratio:0.1,
            },
            num_threads:threads,provider:Some("cpu".into()),..Default::default()
        },
        embedding:SpeakerEmbeddingExtractorConfig{
            model:Some(path(root,&MODELS[1]).to_string_lossy().into_owned()),
            num_threads:threads,provider:Some("cpu".into()),..Default::default()
        },
        clustering:FastClusteringConfig{num_clusters:if expected==0{-1}else{expected as i32},threshold:threshold.clamp(0.45,0.85)},
        // Keep brief replies and do not bridge across short speaker changes.
        min_duration_on:0.15,min_duration_off:0.10,
    };
    let sd=OfflineSpeakerDiarization::create(&config).ok_or("Could not initialize speaker detection.")?;
    if sd.sample_rate()!=16000{return Err("Unexpected speaker model sample rate.".into());}
    let result=sd.process(pcm).ok_or("Could not detect speaker turns.")?;
    let duration=pcm.len() as f32/16000.;
    let segments=result.sort_by_start_time().into_iter().filter_map(|s|{
        if !s.start.is_finite()||!s.end.is_finite()||s.speaker<0{return None;}
        let start=s.start.clamp(0.,duration);let end=s.end.clamp(0.,duration);
        (end>start).then_some(Segment{start,end,speaker:s.speaker})
    }).collect();
    Ok(segments)
}
pub fn write_pcm(file:&mut File,pcm:&[f32])->Result<()>{
    // The same samples consumed by TinyASR, not an independently retimed stream.
    let mut bytes=Vec::with_capacity(pcm.len()*4);
    for sample in pcm {bytes.extend_from_slice(&sample.to_le_bytes());}
    file.write_all(&bytes).map_err(|e|e.to_string())
}
fn read_pcm(p:&Path)->Result<Vec<f32>>{
    let mut f=File::open(p).map_err(|e|e.to_string())?;
    let n=f.metadata().map_err(|e|e.to_string())?.len();
    if n==0||n%4!=0||n/4>i32::MAX as u64{return Err("Invalid or too-long speaker audio.".into());}
    let mut samples=Vec::new();samples.try_reserve_exact((n/4) as usize).map_err(|_|"Not enough RAM for speaker analysis. Disable speaker separation or use a shorter clip.")?;
    let mut buf=[0u8;65536];let mut remaining=n;
    while remaining>0{
        let take=remaining.min(buf.len() as u64) as usize;
        f.read_exact(&mut buf[..take]).map_err(|e|e.to_string())?;
        samples.extend(buf[..take].chunks_exact(4).map(|b|f32::from_le_bytes([b[0],b[1],b[2],b[3]])));
        remaining-=take as u64;
    }
    Ok(samples)
}
// A self-contained subprocess keeps ONNX failures isolated from the GUI and can be cancelled.
pub fn worker(args:&[std::ffi::OsString])->i32 {
    if args.len()!=6{return 2;}
    let root=Path::new(&args[0]);let pcm=Path::new(&args[1]);let output=Path::new(&args[2]);
    let threads=args[3].to_string_lossy().parse::<usize>().unwrap_or(4);
    let expected=args[4].to_string_lossy().parse::<usize>().unwrap_or(0).min(50);
    let threshold=args[5].to_string_lossy().parse::<f32>().ok().filter(|x|x.is_finite()).unwrap_or(DEFAULT_THRESHOLD);
    let result=read_pcm(pcm).and_then(|samples|infer(root,&samples,threads,expected,threshold));
    match serde_json::to_vec(&result).map_err(|e|e.to_string()).and_then(|v|fs::write(output,v).map_err(|e|e.to_string())){
        Ok(())=>0,Err(_)=>3
    }
}
struct ChildGuard(Child);
impl Drop for ChildGuard{fn drop(&mut self){let _=self.0.kill();let _=self.0.wait();}}
pub fn analyze(root:&Path,pcm:&Path,output:&Path,threads:usize,expected:usize,threshold:f32,stop:&AtomicBool)->Result<Vec<Segment>>{
    models::cancelled(stop)?;
    let exe=std::env::current_exe().map_err(|e|e.to_string())?;
    let mut c=Command::new(exe);
    #[cfg(windows)] {use std::os::windows::process::CommandExt;c.creation_flags(0x08000000);}
    c.arg("--diarize-worker").arg(root).arg(pcm).arg(output).arg(threads.to_string()).arg(expected.to_string()).arg(threshold.to_string()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
    let mut child=ChildGuard(c.spawn().map_err(|e|format!("Speaker detection launch: {e}"))?);
    loop{
        models::cancelled(stop)?;
        if let Some(s)=child.0.try_wait().map_err(|e|e.to_string())?{
            if !s.success(){return Err(format!("Speaker detection worker exited with {s}. Verify models or retry with speaker separation disabled."));}
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let bytes=fs::read(output).map_err(|e|format!("Speaker result: {e}"))?;
    let segments:Result<Vec<Segment>>=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;
    segments
}
// Choose the voice with the greatest temporal overlap. Time-adjacent words may
// use a nearby segment when the ASR/diarization boundaries differ slightly.
pub struct SpeakerMatcher<'a>{segments:&'a [Segment],cursor:usize}
impl<'a> SpeakerMatcher<'a>{
    pub fn new(segments:&'a [Segment])->Self{Self{segments,cursor:0}}
    pub fn speaker(&mut self,start:f32,end:f32,previous:Option<i32>)->Option<i32>{
        let tolerance=0.30;
        while self.cursor<self.segments.len() && self.segments[self.cursor].end<start-tolerance {self.cursor+=1;}
        let middle=(start+end)/2.;
        let mut best:Option<(f32,f32,bool,i32)>=None;
        for s in &self.segments[self.cursor..]{
            if s.start>end+tolerance{break;}
            let overlap=(s.end.min(end)-s.start.max(start)).max(0.);
            let distance=if middle<s.start{s.start-middle}else if middle>s.end{middle-s.end}else{0.};
            if overlap==0.&&distance>tolerance{continue;}
            let same=previous==Some(s.speaker);
            let better=best.map_or(true,|(o,d,p,_)|overlap>o||(overlap==o&&(distance<d||(distance==d&&same&&!p))));
            if better{best=Some((overlap,distance,same,s.speaker));}
        }
        best.map(|(_,_,_,id)|id)
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn alternating_speakers_and_gap(){
        let s=[Segment{start:0.,end:1.,speaker:0},Segment{start:1.,end:2.,speaker:1},Segment{start:2.5,end:3.,speaker:0}];
        let mut m=SpeakerMatcher::new(&s);
        assert_eq!(m.speaker(0.2,0.8,None),Some(0));
        assert_eq!(m.speaker(0.95,1.35,Some(0)),Some(1));
        assert_eq!(m.speaker(2.2,2.3,Some(1)),Some(1));
        assert_eq!(m.speaker(2.6,2.9,Some(1)),Some(0));
    }
    #[test]
    #[ignore="Downloads verified models and upstream multi-speaker speech sample; run explicitly in Windows CI"]
    fn actual_speaker_model(){
        let dir=tempfile::tempdir().unwrap();let stop=AtomicBool::new(false);
        prepare(dir.path(),&stop,|_,s|println!("{s}")).unwrap();
        let wav=dir.path().join("sample.wav");
        let response=ureq::get("https://github.com/k2-fsa/sherpa-onnx/releases/download/speaker-segmentation-models/0-four-speakers-zh.wav").timeout(Duration::from_secs(120)).call().unwrap();
        let n=std::io::copy(&mut response.into_reader().take(20_000_000),&mut File::create(&wav).unwrap()).unwrap();
        assert!(n>100_000);
        let wave=sherpa_onnx::Wave::read(&wav.to_string_lossy()).expect("multi-speaker sample");
        assert_eq!(wave.sample_rate(),16000);
        let result=infer(dir.path(),wave.samples(),2,0,DEFAULT_THRESHOLD).unwrap();
        let ids:std::collections::HashSet<_>=result.iter().map(|s|s.speaker).collect();
        println!("Detected {} speakers in {} segments",ids.len(),result.len());
        assert!(ids.len()>=2,"must distinguish multiple speakers");
        let fixed=infer(dir.path(),wave.samples(),2,4,DEFAULT_THRESHOLD).unwrap();
        let fixed_ids:std::collections::HashSet<_>=fixed.iter().map(|s|s.speaker).collect();
        println!("Manual count: {} speakers in {} segments",fixed_ids.len(),fixed.len());
        assert_eq!(fixed_ids.len(),4,"Known speaker count should yield all four speakers");
    }
}
