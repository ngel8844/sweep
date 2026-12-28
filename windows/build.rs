fn main() {
    let version = [
        concat!("VER_MAJOR=", env!("CARGO_PKG_VERSION_MAJOR")),
        concat!("VER_MINOR=", env!("CARGO_PKG_VERSION_MINOR")),
        concat!("VER_PATCH=", env!("CARGO_PKG_VERSION_PATCH")),
    ];
    embed_resource::compile("res/sweep.rc", version)
        .manifest_required()
        .unwrap();
}
