use crate::models::Result;
use std::{fs, io::Write, path::{Path,PathBuf}, time::{SystemTime,UNIX_EPOCH}};
use tinyasr::Word;

#[derive(Clone,Debug)]
pub struct Cue {pub start:f32,pub end:f32,pub text:String}
pub fn cues(words:&[Word],duration:f32,speakers:&[crate::diarization::Segment])->Vec<Cue> {
    let mut out=Vec::new();let mut cur:Option<Cue>=None;
    let mut matcher=crate::diarization::SpeakerMatcher::new(speakers);let mut last_speaker=None;
    for w in words {
        if !w.start.is_finite()||!w.end.is_finite(){continue;}
        let s=w.text.trim(); if s.is_empty(){if w.text.contains('\n'){if let Some(c)=cur.take(){out.push(c);}}continue;}
        let start=w.start.max(0.0);let end=w.end.max(start+0.04);
        let punctuation=s.starts_with([',','.','!','?',':',';',')',']','…']);
        let separator=if w.join||punctuation{""}else{" "};
        let speaker=if punctuation&&cur.is_some(){last_speaker}else{matcher.speaker(start,end,last_speaker)};
        let speaker_changed=!speakers.is_empty()&&cur.is_some()&&speaker!=last_speaker;
        let split=speaker_changed||cur.as_ref().map(|c| !w.join&&!punctuation&&(
            start-c.end>0.85||end-c.start>6.2||c.text.chars().count()+separator.len()+s.chars().count()>80||
            (c.text.ends_with(['.','!','?','…'])&&c.end-c.start>1.0))).unwrap_or(false);
        if split{if let Some(c)=cur.take(){out.push(c);}}
        if let Some(c)=cur.as_mut(){c.text.push_str(separator);c.text.push_str(s);c.end=c.end.max(end);}
        else { cur=Some(Cue{start,end,text:s.to_owned()}); }
        last_speaker=speaker;
    }
    if let Some(c)=cur.take(){out.push(c);}
    for i in 0..out.len(){
        let start=out[i].start;let limit=if i+1<out.len(){(out[i+1].start-0.025).max(start+0.04)}else if duration>0.0{duration}else{f32::INFINITY};
        out[i].end=(out[i].end+0.12).max(start+0.85).min(limit).max(start+0.04);
    }
    out
}
fn stamp(sec:f32,ass:bool)->String{
    let u=if ass{100u64}else{1000};let t=(sec.max(0.0)*u as f32).round() as u64;
    let h=t/(3600*u);let m=t/(60*u)%60;let s=t/u%60;
    if ass{format!("{h}:{m:02}:{s:02}.{:02}",t%u)}else{format!("{h:02}:{m:02}:{s:02},{:03}",t%u)}
}
fn wrap(text:&str)->String{
    let w:Vec<_>=text.split_whitespace().collect();
    if text.chars().count()<=42||w.len()<2{return text.trim().into();}
    let i=(1..w.len()).min_by_key(|&i|{let a=w[..i].join(" ").chars().count();let b=w[i..].join(" ").chars().count();a.abs_diff(b)+2*(a.saturating_sub(42)+b.saturating_sub(42))}).unwrap_or(1);
    format!("{}\n{}",w[..i].join(" "),w[i..].join(" "))
}
fn render(cues:&[Cue],ext:&str)->String{
    let mut out=String::from("\u{feff}");
    if ext=="srt"{for (i,c) in cues.iter().enumerate(){out.push_str(&format!("{}\r\n{} --> {}\r\n{}\r\n\r\n",i+1,stamp(c.start,false),stamp(c.end,false),wrap(&c.text).replace('\n',"\r\n")));}}
    else {out.push_str("[Script Info]\nScriptType: v4.00+\nPlayResX: 1920\nPlayResY: 1080\nWrapStyle: 0\nScaledBorderAndShadow: yes\n\n[V4+ Styles]\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding\nStyle: Default,Tahoma,55,&H00FFFFFF,&H000000FF,&H00000000,&H50000000,0,0,0,0,100,100,0,0,1,3,1,2,80,80,65,1\n\n[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n");
        for c in cues{let text=wrap(&c.text).replace(['{','}'],"").replace('\\',"／").replace('\n',"\\N");out.push_str(&format!("Dialogue: 0,{},{},Default,,0,0,0,,{}\n",stamp(c.start,true),stamp(c.end,true),text));}}
    out
}
pub fn save(video:&Path,lang:&str,items:&[Cue],formats:&[String])->Result<Vec<PathBuf>>{
    let mut outputs=Vec::new();
    let dir=video.parent().ok_or("Invalid video path")?;
    for ext in formats{
        let mut dest=if lang=="fa"{video.with_extension(ext)}else{video.with_extension(format!("{lang}.{ext}"))};
        let mut tmp=tempfile::NamedTempFile::new_in(dir).map_err(|e|e.to_string())?;
        tmp.write_all(render(items,ext).as_bytes()).map_err(|e|e.to_string())?;
        if lang=="fa"{
            if dest.exists(){
                let tag=SystemTime::now().duration_since(UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos();
                let backup=video.with_extension(format!("backup-{tag}.{ext}"));
                fs::copy(&dest,backup).map_err(|e|format!("Cannot back up existing subtitle: {e}"))?;
            }
            tmp.persist(&dest).map_err(|e|e.error.to_string())?;
        }else{
            let mut i=2;
            while dest.exists(){dest=video.with_extension(format!("{lang}.{i}.{ext}"));i+=1;}
            tmp.persist_noclobber(&dest).map_err(|e|e.error.to_string())?;
        }
        outputs.push(dest);
    }
    Ok(outputs)
}
pub fn save_original(video:&Path,lang:&str,items:&[Cue],formats:&[String],enabled:bool)->Result<Vec<PathBuf>>{
    if enabled{save(video,lang,items,formats)}else{Ok(Vec::new())}
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn new_cue_on_speaker_switch_even_without_pause_or_punctuation(){
        let words=vec![
            Word{text:"Are you".into(),start:0.1,end:0.6,join:false},
            Word{text:"ready".into(),start:0.61,end:0.95,join:false},
            Word{text:"Yes".into(),start:1.0,end:1.22,join:false},
            Word{text:"of course".into(),start:1.23,end:1.8,join:false},
            Word{text:"Great".into(),start:1.81,end:2.0,join:false},
        ];
        let turns=vec![
            crate::diarization::Segment{start:0.,end:1.,speaker:7},
            crate::diarization::Segment{start:1.,end:1.81,speaker:3},
            crate::diarization::Segment{start:1.81,end:2.1,speaker:7},
        ];
        let c=cues(&words,2.2,&turns);
        assert_eq!(c.iter().map(|c|c.text.as_str()).collect::<Vec<_>>(),vec!["Are you ready","Yes of course","Great"]);
        assert!(c.windows(2).all(|c|c[0].end<=c[1].start));
        assert_eq!(cues(&words,2.2,&[]).len(),1);
    }
    #[test]fn japanese_joined_tokens_split_at_speaker_boundary(){
        let words=vec![Word{text:"はい".into(),start:0.2,end:0.6,join:true},Word{text:"いいえ".into(),start:0.61,end:1.0,join:true}];
        let turns=vec![crate::diarization::Segment{start:0.,end:0.6,speaker:0},crate::diarization::Segment{start:0.6,end:1.2,speaker:1}];
        let c=cues(&words,1.2,&turns);
        assert_eq!(c.len(),2);
        assert_eq!(c[0].text,"はい");assert_eq!(c[1].text,"いいえ");
    }
    #[test]fn optional_original_and_japanese(){
        let dir=tempfile::tempdir().unwrap();let video=dir.path().join("Movie.mkv");
        let items=vec![Cue{start:1.,end:2.,text:"こんにちは".into()}];
        let form=vec!["srt".into(),"ass".into()];
        assert!(save_original(&video,"ja",&items,&form,false).unwrap().is_empty());
        assert_eq!(fs::read_dir(dir.path()).unwrap().count(),0);
        assert_eq!(save_original(&video,"ja",&items,&form,true).unwrap(),vec![video.with_extension("ja.srt"),video.with_extension("ja.ass")]);
        assert!(fs::read_to_string(video.with_extension("ja.srt")).unwrap().contains("こんにちは"));
    }
    #[test]fn names_and_backup(){
        let dir=tempfile::tempdir().unwrap();let video=dir.path().join("Movie.mkv");
        let s=video.with_extension("srt");fs::write(&s,"old").unwrap();
        let items=vec![Cue{start:1.2,end:3.8,text:"سلام، حالت چطوره؟".into()}];
        let form=vec!["srt".into(),"ass".into()];
        let fa=save(&video,"fa",&items,&form).unwrap();assert_eq!(fa,vec![s.clone(),video.with_extension("ass")]);
        assert!(fs::read_to_string(s).unwrap().contains("00:00:01,200 --> 00:00:03,800"));
        let back=fs::read_dir(dir.path()).unwrap().filter_map(|e|e.ok()).find(|e|e.file_name().to_string_lossy().contains("backup-")).unwrap();
        assert_eq!(fs::read_to_string(back.path()).unwrap(),"old");
        assert_eq!(save(&video,"en",&items,&form).unwrap()[0],video.with_extension("en.srt"));
        assert_eq!(save(&video,"ru",&items,&form).unwrap()[0],video.with_extension("ru.srt"));
    }
}
