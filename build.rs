fn main() {
    println!("cargo:rerun-if-changed=src/native/macos_drop.m");
    println!("cargo:rerun-if-changed=src/native/macos_window.m");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os == "macos" {
        cc::Build::new()
            .file("src/native/macos_drop.m")
            .file("src/native/macos_window.m")
            .flag("-fobjc-arc")
            .flag("-x")
            .flag("objective-c")
            .compile("loomtrak_drop");
        println!("cargo:rustc-link-lib=framework=Cocoa");
    }
}
