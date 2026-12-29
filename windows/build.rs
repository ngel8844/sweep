fn main() {
    // Windows ships the C runtime, so link to that copy rather than bundling
    // one, and only ever load DLLs from the system folder.
    for arg in [
        "/NODEFAULTLIB:libucrt.lib",
        "/DEFAULTLIB:ucrt.lib",
        "/DEPENDENTLOADFLAG:0x800",
    ] {
        println!("cargo:rustc-link-arg-bins={arg}");
    }

    let version = [
        concat!("VER_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
        concat!("VER_MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
        concat!("VER_PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
    ];
    embed_resource::compile("res/sweep.rc", version)
        .manifest_required()
        .unwrap();
}
