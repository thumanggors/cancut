fn main() {
    println!("cargo:rerun-if-changed=assets/cancut.ico");
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(windows)]
    {
        if !std::path::Path::new("assets/cancut.ico").exists() {
            return;
        }
        let mut r = winresource::WindowsResource::new();
        r.set_icon("assets/cancut.ico").set("ProductName", "CanCut").set("FileDescription", "CanCut - editor video").set_language(0x0421);
        if let Err(e) = r.compile() {
            println!("cargo:warning=ikon exe dilewati: {e}");
        }
    }
}
