fn main() {
    #[cfg(target_os = "macos")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        println!("cargo:rerun-if-changed=native/login.m");
        cc::Build::new()
            .file("native/login.m")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("ncm_login");
        for name in ["AppKit", "WebKit", "Foundation"] {
            println!("cargo:rustc-link-lib=framework={name}");
        }
    }
}
