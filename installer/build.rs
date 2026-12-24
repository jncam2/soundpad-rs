fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../assets/icon.ico");
        res.set("ProductName", "SoundPad RS Installer");
        res.set("FileDescription", "Instalador oficial de SoundPad RS para Windows");
        res.set("LegalCopyright", "SoundPad RS");
        if let Err(e) = res.compile() {
            println!("cargo:warning=winresource failed: {}", e);
        }
    }
}
