// Embeds the koko icon in the exe, so Explorer, the taskbar and Programs and Features show it.
fn main() {
    #[cfg(windows)]
    {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../packaging/icons/koko.ico");
        res.set("CompanyName", "7amdi");
        res.set("LegalCopyright", "7amdi, https://7amdi.is-a.dev");
        res.set("FileDescription", "koko");
        res.set("ProductName", "koko");
        res.compile().expect("embed the koko icon");
    }
}
