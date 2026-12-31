fn main() {
    println!("cargo:rerun-if-changed=ui");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("ui/icono.ico").set("ProductName", "Mixer Zaza").set("FileDescription", "Mixer Zaza");
        r.compile().expect("recursos de Windows");
    }
}
