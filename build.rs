//! Embeds the application icon in the Windows executable (Explorer, taskbar,
//! Alt+Tab). Other platforms get theirs from packaging (M6).

fn main() {
    println!("cargo:rerun-if-changed=assets/icon/fuseau.ico");
    #[cfg(windows)]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/icon/fuseau.ico");
        res.compile().expect("embedding the Windows icon");
    }
}
