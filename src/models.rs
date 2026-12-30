use flate2::read::GzDecoder;
use sha1::{Digest, Sha1};
use std::{fs, io::{Read, Write}, path::{Path, PathBuf}, sync::atomic::{AtomicBool, Ordering}, time::Duration};

pub type Result<T> = std::result::Result<T, String>;
pub const ASR_REV: &str = "c2e03f26442ab2e4b9e14c3919a85eede2f86d84";
pub const TT_REV: &str = "7a5531ca12c0712394664dd7dc9f94d888c9a6c5";
#[derive(Clone, Copy)]
pub struct Asset { pub repo: &'static str, pub name: &'static str, pub size: usize, sha: &'static str }
macro_rules! asset {($repo:literal,$name:literal,$size:literal,$sha:literal) => { Asset{repo:$repo,name:$name,size:$size,sha:$sha} }}
pub const ASSETS: &[Asset] = &[
    asset!("tinyasr","en-ru-uk.tzf.gz",33400935,"b3c9fc7d8f0270eaeae847dfb85d43e81450308f"),
    asset!("tinyasr","silero_vad.onnx.gz",1936861,"a7c248644718ed29544de783889463a292995045"),
    asset!("tinyasr","tinylid.bin.gz",3878012,"80dfd7679551ab9c2e8e4319e77810aeadea3dd8"),
    asset!("tinytranslate","core.ttpack.gz",25417297,"50403975f8e200331e5a5ee5c370956f3fa8d4ff"),
    asset!("tinytranslate","en.ttpack.gz",3379341,"899a8b25308821325e2ce0fa9db2f433e4cb7f9a"),
    asset!("tinytranslate","en_in.ttpack.gz",7045355,"22354445ca6dab2309506a553849c8fef42ed957"),
    asset!("tinytranslate","ru.ttpack.gz",3397292,"e9bcefee2d9af13b1dda0a0dcb4a424c75a25312"),
    asset!("tinytranslate","ru_in.ttpack.gz",7020295,"00420ea08d4709ed69427ebb484431b1db45a616"),
    asset!("tinytranslate","fa.ttpack.gz",3387800,"05258c8f8078f31419a20b33866bd6585c34110a"),
    asset!("tinytranslate","fa_out.ttpack.gz",7398815,"7b3e5294c7be9e76a493c5c8f0b32435b83f1eb6"),
];
pub fn path_for(root: &Path, a: &Asset) -> PathBuf { root.join(a.repo).join(a.name) }
pub fn status(root: &Path) -> (usize,u64,u64) {
    let mut ready=0; let mut bytes=0;
    for a in ASSETS {
        if fs::metadata(path_for(root,a)).map(|m|m.is_file() && m.len()==a.size as u64).unwrap_or(false) {ready+=1;bytes+=a.size as u64;}
    }
    (ready,bytes,ASSETS.iter().map(|a|a.size as u64).sum())
}
pub fn cancelled(stop:&AtomicBool)->Result<()> { if stop.load(Ordering::Relaxed){Err("Cancelled".into())}else{Ok(())} }
fn valid(a:&Asset,buf:&[u8])->bool {
    if buf.len()!=a.size {return false;}
    let mut hasher=Sha1::new();
    hasher.update(format!("blob {}\0",buf.len()).as_bytes());hasher.update(buf);
    format!("{:x}",hasher.finalize())==a.sha
}
pub fn ensure(root:&Path,a:&Asset,stop:&AtomicBool,progress:impl Fn(f32))->Result<Vec<u8>> {
    cancelled(stop)?;
    let dest=path_for(root,a);
    if let Ok(buf)=fs::read(&dest) { if valid(a,&buf){progress(1.0);return Ok(buf);} }
    let parent=dest.parent().ok_or("Invalid model directory")?;
    fs::create_dir_all(parent).map_err(|e|e.to_string())?;
    let rev=if a.repo=="tinyasr"{ASR_REV}else{TT_REV};
    let url=format!("https://raw.githubusercontent.com/dkaraush/{}/{}/models/{}",a.repo,rev,a.name);
    let res=ureq::get(&url).timeout(Duration::from_secs(300)).call().map_err(|e|format!("Download {}: {e}",a.name))?;
    let mut reader=res.into_reader(); let mut buf=Vec::with_capacity(a.size); let mut chunk=[0u8;65536];
    loop { cancelled(stop)?; let n=reader.read(&mut chunk).map_err(|e|e.to_string())?;if n==0{break;}
        buf.extend_from_slice(&chunk[..n]);if buf.len()>a.size{return Err("Model size mismatch".into());}
        progress(buf.len() as f32/a.size as f32);
    }
    if !valid(a,&buf){return Err(format!("Checksum mismatch: {}",a.name));}
    let mut tmp=tempfile::NamedTempFile::new_in(parent).map_err(|e|e.to_string())?;
    tmp.write_all(&buf).map_err(|e|e.to_string())?;
    tmp.persist(&dest).map_err(|e|e.error.to_string())?;
    progress(1.0);Ok(buf)
}
pub fn unpack(root:&Path,repo:&str,name:&str,stop:&AtomicBool)->Result<Vec<u8>> {
    let gz=format!("{name}.gz");
    let a=ASSETS.iter().find(|a|a.repo==repo&&a.name==gz).ok_or("Unknown model")?;
    let bytes=ensure(root,a,stop, |_| {})?;
    cancelled(stop)?;
    let mut out=Vec::new();GzDecoder::new(&bytes[..]).read_to_end(&mut out).map_err(|e|e.to_string())?;Ok(out)
}
