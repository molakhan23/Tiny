fn main(){
    println!("cargo:rerun-if-changed=installer/app.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref()==Ok("windows"){
        let mut res=winresource::WindowsResource::new();
        res.set_icon("installer/app.ico");
        res.set("ProductName","TinySubtitle Native");
        res.set("FileDescription","TinySubtitle — Native Offline Subtitle Creator");
        res.compile().expect("compile Windows application resources");
    }
}
