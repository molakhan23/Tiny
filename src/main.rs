#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod catalog;
mod diarization;
mod engine;
mod models;
mod subtitles;

use eframe::egui::{self,Color32,RichText,FontId,Stroke,Vec2};
use engine::{Event,Job,Settings};
use serde::{Deserialize,Serialize};
use std::{fs,path::{Path,PathBuf},sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},time::Duration};

const BLUE:Color32=Color32::from_rgb(105,154,255);
const MUTED:Color32=Color32::from_rgb(148,164,187);
const GREEN:Color32=Color32::from_rgb(86,211,159);
const RED:Color32=Color32::from_rgb(244,130,143);
const PANEL:Color32=Color32::from_rgb(23,32,48);
const BG:Color32=Color32::from_rgb(12,17,28);
const LINE:Color32=Color32::from_rgb(45,59,80);

#[derive(Serialize,Deserialize)]
struct Config{
    models:PathBuf,srt:bool,ass:bool,informal:bool,threads:usize,
    #[serde(default="catalog::default_languages")] languages:Vec<String>,
    #[serde(default="default_keep_original")] keep_original:bool,
    #[serde(default="default_keep_original")] separate_speakers:bool,
    #[serde(default)] expected_speakers:usize,
    #[serde(default="default_sensitivity")] speaker_sensitivity:usize,
}
fn default_keep_original()->bool{true}
fn default_sensitivity()->usize{1}
fn data_dir()->PathBuf{
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(||std::env::temp_dir()).join("TinySubtitleNative")
}
fn old_models()->PathBuf{
    let old=data_dir().with_file_name("TinySubtitle");
    if let Ok(s)=fs::read_to_string(old.join("settings.json")){
        if let Ok(v)=serde_json::from_str::<serde_json::Value>(s.trim_start_matches('\u{feff}')){
            if let Some(p)=v["models"].as_str(){let path=PathBuf::from(p);if path.is_dir(){return path;}}
        }
    }
    if old.join("models").is_dir(){old.join("models")}else{data_dir().join("models")}
}
fn cfg_load()->Config{
    if let Ok(s)=fs::read_to_string(data_dir().join("settings.json")){if let Ok(c)=serde_json::from_str::<Config>(&s){return c;}}
    Config{models:old_models(),srt:true,ass:true,informal:true,languages:catalog::default_languages(),keep_original:true,separate_speakers:true,expected_speakers:0,speaker_sensitivity:1,threads:std::thread::available_parallelism().map(|n|n.get().min(8)).unwrap_or(4)}
}
#[derive(Clone)]
struct Row{job:Job,stage:String,detail:String,progress:f32,outputs:Vec<PathBuf>}
struct App{
    cfg:Config, rows:Vec<Row>, next_id:usize, busy:bool, model_run:bool, rx:Option<mpsc::Receiver<Event>>, stop:Arc<AtomicBool>,
    ffmpeg:bool, notice:String, model_progress:f32, model_detail:String, max_threads:usize,
    language_window:bool,language_search:String,
}
impl App{
    fn new(cc:&eframe::CreationContext<'_>)->Self{
        let mut v=egui::Visuals::dark();
        v.panel_fill=BG;v.window_fill=PANEL;v.override_text_color=Some(Color32::from_rgb(234,240,249));
        v.selection.bg_fill=Color32::from_rgb(52,91,158);v.selection.stroke=Stroke::new(1.0,BLUE);
        v.widgets.inactive.bg_fill=Color32::from_rgb(33,45,65);v.widgets.hovered.bg_fill=Color32::from_rgb(46,65,95);v.widgets.active.bg_fill=Color32::from_rgb(55,87,143);
        cc.egui_ctx.set_visuals(v);
        let mut style=(*cc.egui_ctx.style()).clone();style.spacing.item_spacing=Vec2::new(9.,9.);style.spacing.button_padding=Vec2::new(12.,8.);cc.egui_ctx.set_style(style);
        if let Ok(w)=std::env::var("WINDIR"){
            if let Ok(bytes)=fs::read(Path::new(&w).join("Fonts").join("tahoma.ttf")){
                let mut fonts=egui::FontDefinitions::default();fonts.font_data.insert("Tahoma".into(),Arc::new(egui::FontData::from_owned(bytes)));
                fonts.families.entry(egui::FontFamily::Proportional).or_default().push("Tahoma".into());cc.egui_ctx.set_fonts(fonts);
            }
        }
        let max_threads=std::thread::available_parallelism().map(|n|n.get()).unwrap_or(4).max(1);
        let mut cfg=cfg_load();cfg.threads=cfg.threads.clamp(1,max_threads);cfg.languages.retain(|c|catalog::language(c).is_some());cfg.languages.sort();cfg.languages.dedup();if cfg.languages.is_empty(){cfg.languages=catalog::default_languages();}
        Self{cfg,rows:vec![],next_id:1,busy:false,model_run:false,rx:None,stop:Arc::new(AtomicBool::new(false)),ffmpeg:engine::ffmpeg_ready(),notice:String::new(),model_progress:0.,model_detail:String::new(),max_threads,language_window:false,language_search:String::new()}
    }
    fn save(&self){let d=data_dir();if fs::create_dir_all(&d).is_ok(){if let Ok(s)=serde_json::to_string_pretty(&self.cfg){let _=fs::write(d.join("settings.json"),s);}}}
    fn settings(&self)->Settings{
        let mut formats=Vec::new();if self.cfg.srt{formats.push("srt".into());}if self.cfg.ass{formats.push("ass".into());}
        Settings{models:self.cfg.models.clone(),threads:self.cfg.threads,formats,informal:self.cfg.informal,languages:self.cfg.languages.clone(),keep_original:self.cfg.keep_original,separate_speakers:self.cfg.separate_speakers,expected_speakers:self.cfg.expected_speakers,speaker_sensitivity:self.cfg.speaker_sensitivity}
    }
    fn add(&mut self,files:Vec<PathBuf>){
        for file in files{
            if !engine::is_media(&file)||self.rows.iter().any(|r|r.job.file==file){continue;}
            match engine::probe(&file){
                Ok(video)=>{
                    let track=video.tracks.iter().position(|t|self.cfg.languages.iter().any(|l|catalog::matches_track(l,&t.language))).unwrap_or(0);
                    self.rows.push(Row{job:Job{id:self.next_id,file,video,track,lang:"auto".into()},stage:"Queued".into(),detail:"Ready to process".into(),progress:0.,outputs:vec![]});self.next_id+=1;
                }
                Err(e)=>self.notice=format!("{}: {}",file.display(),e),
            }
        }
    }
    fn pick_files(&mut self){if let Some(v)=rfd::FileDialog::new().add_filter("Movies and audio",&["mkv","mp4","mov","avi","webm","m4v","ts","mp3","wav","flac","m4a","aac"]).pick_files(){self.add(v);}}
    fn pick_folder(&mut self){if let Some(d)=rfd::FileDialog::new().pick_folder(){if let Ok(r)=fs::read_dir(d){let mut v:Vec<_>=r.filter_map(|x|x.ok()).filter(|x|x.file_type().map(|t|t.is_file()).unwrap_or(false)).map(|e|e.path()).collect();v.sort();self.add(v);}}}
    fn choose_models(&mut self){if let Some(p)=rfd::FileDialog::new().pick_folder(){
        let nested=p.join("models");self.cfg.models=if nested.is_dir(){nested}else{p};self.model_detail.clear();self.save();
    }}
    fn start(&mut self,only:Option<usize>){
        if self.busy||!self.ffmpeg{return;}
        if self.cfg.languages.is_empty(){self.notice="Enable at least one source language.".into();return;}
        let settings=self.settings();if settings.formats.is_empty(){self.notice="Choose SRT or ASS.".into();return;}
        let jobs:Vec<_>=self.rows.iter_mut().filter(|r|only.map_or(r.stage!="Done",|id|id==r.job.id)).map(|r|{r.stage="Waiting".into();r.detail="In queue".into();r.progress=0.;r.outputs.clear();r.job.clone()}).collect();
        if jobs.is_empty(){return;}
        self.stop=Arc::new(AtomicBool::new(false));let stop=self.stop.clone();let(tx,rx)=mpsc::channel();self.rx=Some(rx);self.busy=true;self.model_run=false;self.notice.clear();
        std::thread::spawn(move||engine::run(jobs,settings,stop,tx));
    }
    fn prepare(&mut self){if self.busy||self.cfg.languages.is_empty(){return;}self.stop=Arc::new(AtomicBool::new(false));let stop=self.stop.clone();let(tx,rx)=mpsc::channel();
        self.rx=Some(rx);self.busy=true;self.model_run=true;self.model_progress=0.;let s=self.settings();
        std::thread::spawn(move||engine::prepare(s,stop,tx));
    }
    fn poll(&mut self){
        let events:Vec<_>=self.rx.as_ref().map(|r|r.try_iter().collect()).unwrap_or_default();
        for event in events{
            match event{
                Event::Job{id,stage,progress,detail,outputs}=>{if let Some(r)=self.rows.iter_mut().find(|r|r.job.id==id){r.stage=stage.into();r.progress=progress;r.detail=detail;if let Some(o)=outputs{r.outputs=o;}}}
                Event::Model{progress,detail}=>{self.model_progress=progress;self.model_detail=detail;}
                Event::Complete=>{self.busy=false;self.model_run=false;self.rx=None;}
            }
        }
        if self.busy{
            // A panic or disconnected worker must not leave the interface locked.
            if let Some(rx)=&self.rx{
                match rx.try_recv(){
                    Err(mpsc::TryRecvError::Disconnected)=>{self.busy=false;self.model_run=false;self.notice="Worker stopped unexpectedly.".into();self.rx=None;for r in &mut self.rows{if !matches!(r.stage.as_str(),"Done"|"Failed"|"Cancelled"|"Queued"){r.stage="Failed".into();r.detail="Worker disconnected".into();}}}
                    Ok(event)=>{match event{
                        Event::Job{id,stage,progress,detail,outputs}=>if let Some(r)=self.rows.iter_mut().find(|r|r.job.id==id){r.stage=stage.into();r.progress=progress;r.detail=detail;if let Some(o)=outputs{r.outputs=o;}},
                        Event::Model{progress,detail}=>{self.model_progress=progress;self.model_detail=detail;},
                        Event::Complete=>{self.busy=false;self.model_run=false;self.rx=None;}
                    }}
                    Err(mpsc::TryRecvError::Empty)=>{}
                }
            }
        }
    }
    fn sidebar(&mut self,ui:&mut egui::Ui){
        ui.add_space(10.);ui.heading("Output settings");ui.add_space(6.);
        let mut changed=false;
        ui.add_enabled_ui(!self.busy,|ui|{
            changed|=ui.checkbox(&mut self.cfg.srt,"SRT  — universal subtitle").changed();
            changed|=ui.checkbox(&mut self.cfg.ass,"ASS  — styled subtitle").changed();
            if !self.cfg.ass&&!self.cfg.srt{self.cfg.srt=true;}
            changed|=ui.checkbox(&mut self.cfg.keep_original,"Save original-language subtitles").on_hover_text("When off, only Persian subtitle files are created. Existing original files are not removed.").changed();
            changed|=ui.checkbox(&mut self.cfg.separate_speakers,"Separate speakers").on_hover_text("Identify anonymous speaker turns using local audio analysis, then start a new subtitle on each turn.").changed();
            if self.cfg.separate_speakers{
                ui.horizontal_wrapped(|ui|{
                    ui.label(RichText::new("Speaker count").small().color(MUTED));
                    changed|=ui.add(egui::Slider::new(&mut self.cfg.expected_speakers,0..=30).custom_formatter(|n,_|if n==0.{"Auto".into()}else{format!("{n:.0}")})).on_hover_text("Leave at Auto unless you know the number of speakers.").changed();
                });
                if self.cfg.expected_speakers==0{
                    ui.horizontal_wrapped(|ui|{
                        ui.label(RichText::new("Voice matching").small().color(MUTED));
                        let labels=["More splits","Balanced","Fewer splits"];
                        let before=self.cfg.speaker_sensitivity.min(2);
                        egui::ComboBox::from_id_salt("speaker_sensitivity").selected_text(labels[before]).show_ui(ui,|ui|{
                            for (i,label) in labels.into_iter().enumerate(){changed|=ui.selectable_value(&mut self.cfg.speaker_sensitivity,i,label).changed();}
                        });
                    });
                }
                let ready=diarization::downloaded(&self.cfg.models);
                ui.label(RichText::new(if ready{"Speaker models downloaded"}else{"Speaker models: ~46 MB one-time download"}).small().color(if ready{GREEN}else{MUTED}));
            }
            ui.add_space(7.);ui.label(RichText::new("TRANSLATION").small().color(MUTED));
            changed|=ui.checkbox(&mut self.cfg.informal,"Conversational Persian").changed();
            ui.add_space(7.);ui.label(RichText::new("CPU THREADS").small().color(MUTED));
            changed|=ui.add(egui::Slider::new(&mut self.cfg.threads,1..=self.max_threads).text("threads")).changed();
        });
        if changed{self.save();}
        ui.add_space(12.);ui.separator();ui.add_space(9.);
        ui.label(RichText::new("OUTPUT NAMES").small().color(MUTED));
        if self.cfg.srt{ui.label(RichText::new("Movie.srt   Persian").monospace().color(BLUE));}
        if self.cfg.ass{ui.label(RichText::new("Movie.ass   Persian").monospace().color(BLUE));}
        if self.cfg.keep_original{
            if self.cfg.srt{ui.label(RichText::new("Movie.ja.srt   Original (example)").monospace().color(MUTED));}
            if self.cfg.ass{ui.label(RichText::new("Movie.ja.ass   Original (example)").monospace().color(MUTED));}
        }
        ui.add_space(12.);ui.separator();ui.add_space(9.);ui.heading("Language packs");
        ui.label(RichText::new(format!("{} enabled / {} supported",self.cfg.languages.len(),catalog::LANGUAGES.len())).color(MUTED));
        ui.label(RichText::new(self.cfg.languages.iter().map(|c|catalog::label(c)).collect::<Vec<_>>().join(", ")).small().color(MUTED));
        if ui.button("Manage languages").clicked(){self.language_window=true;}
        let (ready,count,bytes,total)=models::status(&self.cfg.models,&self.cfg.languages);
        ui.horizontal(|ui|{ui.label(RichText::new(format!("{ready} / {count} files")).color(if ready==count{GREEN}else{MUTED}));ui.label(RichText::new(format!("{:.1} MB",bytes as f64/1e6)).small().color(MUTED));});
        let progress=if self.busy&&self.model_run{self.model_progress}else if total>0{bytes as f32/total as f32}else{0.};
        ui.add(egui::ProgressBar::new(progress).fill(BLUE).show_percentage());
        if !self.model_detail.is_empty(){ui.label(RichText::new(&self.model_detail).small().color(MUTED));}
        if ui.add_enabled(!self.busy,egui::Button::new(if ready==count&&(!self.cfg.separate_speakers||diarization::downloaded(&self.cfg.models)){"Verify selected models"}else{"Download selected models"})).clicked(){self.prepare();}
        if ui.add_enabled(!self.busy,egui::Button::new("Use existing models folder")).clicked(){self.choose_models();}
        ui.label(RichText::new(self.cfg.models.display().to_string()).small().color(MUTED));
        ui.add_space(12.);ui.separator();ui.add_space(8.);
        ui.label(RichText::new(if self.ffmpeg{"● FFmpeg / FFprobe ready"}else{"● FFmpeg missing from PATH"}).color(if self.ffmpeg{GREEN}else{RED}));
        if ui.add_enabled(!self.busy,egui::Button::new("Check again")).clicked(){self.ffmpeg=engine::ffmpeg_ready();}
        ui.add_space(8.);ui.label(RichText::new("Native Rust · CPU inference · no browser").small().color(MUTED));
    }
    fn languages_dialog(&mut self,ctx:&egui::Context){
        if !self.language_window{return;}
        let mut open=self.language_window;
        let mut changed=false;
        egui::Window::new("Manage languages").open(&mut open).default_width(500.).default_height(520.).resizable(true).show(ctx,|ui|{
            ui.label("Enable source languages to use in the queue. Download only selected models.");
            ui.add(egui::TextEdit::singleline(&mut self.language_search).hint_text("Search language or code"));
            let search=self.language_search.trim().to_lowercase();
            ui.separator();
            egui::ScrollArea::vertical().max_height(340.).auto_shrink([false,true]).show(ui,|ui|{
                for l in catalog::LANGUAGES{
                    if !search.is_empty()&&!l.name.to_lowercase().contains(&search)&&!l.code.contains(&search){continue;}
                    let mut enabled=self.cfg.languages.iter().any(|c|c==l.code);
                    ui.horizontal(|ui|{
                        let before=enabled;
                        if ui.add_enabled(!self.busy,egui::Checkbox::new(&mut enabled,format!("{} ({})",l.name,l.code))).changed(){
                            if enabled {self.cfg.languages.push(l.code.to_owned());changed=true;}
                            else if self.cfg.languages.len()>1{self.cfg.languages.retain(|c|c!=l.code);changed=true;}
                            else if before{self.notice="Keep at least one language enabled.".into();}
                        }
                        let (_,_,bytes,total)=models::status(&self.cfg.models,&[l.code.to_owned()]);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                            if bytes==total{ui.label(RichText::new("Downloaded").small().color(GREEN));}
                            else{ui.label(RichText::new(format!("{:.1} MB missing",(total-bytes) as f64/1e6)).small().color(MUTED));}
                        });
                    });
                }
            });
            ui.separator();
            let (_,_,bytes,total)=models::status(&self.cfg.models,&self.cfg.languages);
            ui.label(format!("{} enabled · {:.1} MB to download (shared files counted once)",self.cfg.languages.len(),(total-bytes) as f64/1e6));
            if self.busy&&self.model_run{ui.add(egui::ProgressBar::new(self.model_progress).show_percentage());ui.label(&self.model_detail);}
            ui.horizontal(|ui|{
                if ui.add_enabled(!self.busy,egui::Button::new(if bytes==total&&(!self.cfg.separate_speakers||diarization::downloaded(&self.cfg.models)){"Verify selected"}else{"Download selected"}).fill(Color32::from_rgb(54,111,233))).clicked(){self.prepare();}
                if self.busy&&self.model_run&&ui.button("Cancel download").clicked(){self.stop.store(true,Ordering::Relaxed);}
                if ui.button("Done").clicked(){self.language_window=false;}
            });
        });
        self.language_window &= open;
        if changed{
            self.cfg.languages.sort();
            for r in &mut self.rows{if r.job.lang!="auto"&&!self.cfg.languages.contains(&r.job.lang){r.job.lang="auto".into();}}
            self.model_detail.clear();self.save();
        }
    }

}
impl Drop for App{fn drop(&mut self){self.stop.store(true,Ordering::Relaxed);}}
fn format_duration(s:f32)->String{let n=s.max(0.) as u64;format!("{:02}:{:02}:{:02}",n/3600,n/60%60,n%60)}
fn color_for(stage:&str)->Color32{match stage{"Done"=>GREEN,"Failed"=>RED,"Queued"|"Waiting"|"Cancelled"=>MUTED,_=>BLUE}}
impl eframe::App for App{
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame){
        self.poll();
        if self.busy{ctx.request_repaint_after(Duration::from_millis(100));}
        let dropped:Vec<_>=ctx.input(|i|i.raw.dropped_files.iter().filter_map(|f|f.path.clone()).collect());
        if !self.busy&&!dropped.is_empty(){self.add(dropped);}
        egui::TopBottomPanel::top("top").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(15))).show(ctx,|ui|{
            ui.horizontal(|ui|{ui.label(RichText::new("◈").size(30.).color(BLUE));ui.vertical(|ui|{ui.label(RichText::new("TinySubtitle").size(22.).strong());ui.label(RichText::new("NATIVE DESKTOP  /  3.2.1").small().color(MUTED));});ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{ui.label(RichText::new("●  LOCAL PROCESSING").color(GREEN).small());});});
        });
        egui::SidePanel::right("settings").resizable(false).default_width(308.).frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(16))).show(ctx,|ui|{egui::ScrollArea::vertical().show(ui,|ui|self.sidebar(ui));});
        egui::TopBottomPanel::bottom("bottom").frame(egui::Frame::new().fill(PANEL).inner_margin(egui::Margin::same(15))).show(ctx,|ui|{
            let done=self.rows.iter().filter(|r|r.stage=="Done").count();
            let total=self.rows.len();let avg=if total>0{self.rows.iter().map(|r|r.progress).sum::<f32>()/total as f32}else{0.};
            ui.horizontal(|ui|{
                ui.vertical(|ui|{ui.label(RichText::new(format!("{done} / {total} complete")).strong().size(15.));ui.label(RichText::new(if self.busy{"Processing locally"}else{"Ready to create subtitles"}).small().color(MUTED));});
                ui.add_sized([ui.available_width().max(200.)-145.,22.],egui::ProgressBar::new(avg).fill(BLUE).show_percentage());
                if self.busy{if ui.button("■  Stop").clicked(){self.stop.store(true,Ordering::Relaxed);self.notice="Stopping after the current recognition/translation step…".into();}}
                else if ui.add_enabled(self.ffmpeg&&self.rows.iter().any(|r|r.stage!="Done"),egui::Button::new(RichText::new("▶  Start").strong()).fill(Color32::from_rgb(54,111,233))).clicked(){self.start(None);}
            });
        });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(egui::Margin::same(18))).show(ctx,|ui|{
            ui.label(RichText::new("Movie queue").size(25.).strong());
            ui.label(RichText::new("Add videos, choose audio language and export Persian subtitles.").color(MUTED));
            ui.add_space(7.);
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(!self.busy,egui::Button::new(RichText::new("+ Add files").strong()).fill(Color32::from_rgb(54,111,233))).clicked(){self.pick_files();}
                if ui.add_enabled(!self.busy,egui::Button::new("Add folder")).clicked(){self.pick_folder();}
                if ui.add_enabled(!self.busy&&!self.rows.is_empty(),egui::Button::new("Clear queue")).clicked(){self.rows.clear();}
                ui.label(RichText::new(format!("{} files",self.rows.len())).color(MUTED));
            });
            if !self.notice.is_empty(){ui.label(RichText::new(&self.notice).color(RED).small());}
            ui.add_space(6.);
            if self.rows.is_empty(){
                ui.vertical_centered(|ui|{ui.add_space(70.);ui.label(RichText::new("▣").size(52.).color(BLUE));ui.heading("Drop your movies here");ui.label(RichText::new("MKV, MP4, AVI, MOV and audio files").color(MUTED));ui.add_space(12.);if ui.add_enabled(!self.busy,egui::Button::new("Browse files")).clicked(){self.pick_files();}});
            }else{
                let mut remove=None;let mut retry=None;
                let busy=self.busy;
                let enabled=&self.cfg.languages;
                egui::ScrollArea::vertical().auto_shrink([false,false]).show(ui,|ui|{
                    for r in &mut self.rows{
                        egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.,LINE)).corner_radius(egui::CornerRadius::same(10)).inner_margin(egui::Margin::same(13)).show(ui,|ui|{
                            ui.horizontal(|ui|{
                                ui.label(RichText::new("▶").size(18.).color(BLUE));
                                ui.vertical(|ui|{ui.label(RichText::new(r.job.file.file_name().unwrap_or_default().to_string_lossy()).strong().size(15.));ui.label(RichText::new(format!("{}  ·  {} audio tracks",format_duration(r.job.video.duration),r.job.video.tracks.len())).small().color(MUTED));});
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                                    if ui.add_enabled(!busy,egui::Button::new("×")).on_hover_text("Remove from queue").clicked(){remove=Some(r.job.id);}
                                    if ui.button("Folder").clicked(){if let Some(d)=r.job.file.parent(){let _=engine::command("explorer.exe").arg(d).spawn();}}
                                    if matches!(r.stage.as_str(),"Done"|"Failed"|"Cancelled")&&ui.add_enabled(!busy,egui::Button::new("Retry")).clicked(){retry=Some(r.job.id);}
                                    ui.label(RichText::new(&r.stage).color(color_for(&r.stage)).strong());
                                });
                            });
                            ui.add_enabled_ui(!busy,|ui|{
                                ui.horizontal_wrapped(|ui|{
                                    ui.label(RichText::new("Language").small().color(MUTED));
                                    egui::ComboBox::from_id_salt(("lang",r.job.id)).selected_text(catalog::label(&r.job.lang)).show_ui(ui,|ui|{ui.selectable_value(&mut r.job.lang,"auto".into(),"Auto detect");for l in catalog::LANGUAGES.iter().filter(|l|enabled.iter().any(|c|c==l.code)){ui.selectable_value(&mut r.job.lang,l.code.to_owned(),l.name);}});
                                    ui.label(RichText::new("Track").small().color(MUTED));
                                    let selected=r.job.video.tracks.get(r.job.track).map(|t|t.label.as_str()).unwrap_or("Audio");
                                    egui::ComboBox::from_id_salt(("track",r.job.id)).width(210.).selected_text(selected).show_ui(ui,|ui|{for(i,t)in r.job.video.tracks.iter().enumerate(){ui.selectable_value(&mut r.job.track,i,&t.label);}});
                                });
                            });
                            ui.add(egui::ProgressBar::new(r.progress.clamp(0.,1.)).fill(color_for(&r.stage)).show_percentage());
                            ui.label(RichText::new(&r.detail).small().color(color_for(&r.stage)));
                            if !r.outputs.is_empty(){ui.horizontal_wrapped(|ui|for p in &r.outputs{ui.label(RichText::new(p.file_name().unwrap_or_default().to_string_lossy()).small().color(GREEN));});}
                        });ui.add_space(9.);
                    }
                });
                if let Some(id)=remove{self.rows.retain(|r|r.job.id!=id);}
                if let Some(id)=retry{self.start(Some(id));}
            }
        });
        self.languages_dialog(ctx);
    }
}
fn main()->eframe::Result<()>{
    let args:Vec<_>=std::env::args_os().skip(1).collect();
    if args.first().map(|s|s=="--diarize-worker").unwrap_or(false){
        std::process::exit(diarization::worker(&args[1..]));
    }
    let options=eframe::NativeOptions{viewport:egui::ViewportBuilder::default().with_inner_size([1180.,780.]).with_min_inner_size([780.,520.]),..Default::default()};
    eframe::run_native("TinySubtitle Native",options,Box::new(|cc|Ok(Box::new(App::new(cc)))))
}
