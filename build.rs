fn main() {
    if cfg!(target_os = "windows") {
        let mut r = winresource::WindowsResource::new();
        r.set("ProductName", "Virtual Moniknator");
        r.set("FileDescription", "Native hardware dashboard");
        r.set_icon("assets/virtual-moniknator.ico");
        r.compile().unwrap();
    }
}
