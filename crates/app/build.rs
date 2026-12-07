fn main() {
    println!("cargo::rerun-if-changed=assets/icon.ico");
    // 用 CARGO_CFG_TARGET_OS 而不是 cfg!(windows)：构建脚本在宿主机上运行，宿主与目标可能不同
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("failed to embed Windows resources");
    }
}
