fn main() {
    println!("cargo:rerun-if-changed=Assets/CacheCare.ico");
    println!("cargo:rerun-if-changed=app.manifest");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("Assets/CacheCare.ico");
        res.set_manifest_file("app.manifest");
        res.set("ProductName", "CacheCare");
        res.set("FileDescription", "CacheCare Windows Cache Cleaner");
        res.set("ProductVersion", env!("CARGO_PKG_VERSION"));
        res.set("FileVersion", env!("CARGO_PKG_VERSION"));
        if let Err(err) = res.compile() {
            panic!("Failed to compile Windows resources: {err}");
        }
    }
}
