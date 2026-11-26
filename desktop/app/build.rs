// Windows: embed the app icon (resource id 1, which gpui loads for the window and taskbar)
// and version info shown in Explorer's Properties > Details.
fn main() {
    println!("cargo:rerun-if-changed=../../packaging/icons/hudlink.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("../../packaging/icons/hudlink.ico")
            .set("ProductName", "HUDLink")
            .set("FileDescription", "HUDLink")
            .set("CompanyName", "HUDLink")
            .set("LegalCopyright", "MIT License");
        if let Err(e) = res.compile() {
            // Cross builds without windres still work, just without the icon.
            println!("cargo:warning=no Windows resources embedded: {e}");
        }
    }
}
