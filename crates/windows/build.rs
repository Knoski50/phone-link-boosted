fn main() {
    println!("cargo:rerun-if-changed=../../packaging/mobsync.ico");
    println!("cargo:rerun-if-changed=../../packaging/mobsync.manifest");
    println!("cargo:rerun-if-env-changed=MOBSYNC_RELEASE_REPO");
    println!("cargo:rerun-if-env-changed=MOBSYNC_UPDATE_PUBLIC_KEY");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        slint_build::compile_with_config(
            "ui/desktop.slint",
            slint_build::CompilerConfiguration::new().with_style("fluent".into()),
        )
        .expect("compile MobSync Slint interface");
        winresource::WindowsResource::new()
            .set_icon("../../packaging/mobsync.ico")
            .set_manifest_file("../../packaging/mobsync.manifest")
            .set("ProductName", "MobSync")
            .set("FileDescription", "MobSync")
            .compile()
            .unwrap();
    }
}
