//! Embeds the icon and the version information into the Windows executables.
fn main() {
    println!("cargo:rerun-if-changed=assets/vst3-list.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut resources = winresource::WindowsResource::new();
        resources.set_icon("assets/vst3-list.ico");
        if let Err(error) = resources.compile() {
            println!("cargo:warning=executable built without icon: {error}");
        }
    }
}
