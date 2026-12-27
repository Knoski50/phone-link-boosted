fn main() {
    println!("cargo:rerun-if-changed=../../packaging/mobsync.ico");
    println!("cargo:rerun-if-changed=../../packaging/mobsync.manifest");
    println!("cargo:rerun-if-env-changed=MOBSYNC_RELEASE_REPO");
    println!("cargo:rerun-if-env-changed=MOBSYNC_UPDATE_PUBLIC_KEY");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=native/presenter.cpp");
        cc::Build::new()
            .cpp(true)
            .cpp_link_stdlib(None)
            .file("native/presenter.cpp")
            .compile("mobsync_presenter");
        println!("cargo:rustc-link-lib=d2d1");
        winresource::WindowsResource::new()
            .set_icon("../../packaging/mobsync.ico")
            .set_manifest_file("../../packaging/mobsync.manifest")
            .set("ProductName", "MobSync")
            .set("FileDescription", "MobSync")
            .compile()
            .unwrap();
    }
}
