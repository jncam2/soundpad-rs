fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set("ProductName", "SoundPad RS");
        res.set("FileDescription", "SoundPad RS — Broadcast Audio Workstation");
        res.set("LegalCopyright", "SoundPad RS");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource failed: {}", e);
        }
    }
}
