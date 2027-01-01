// build.rs 会在编译主程序之前自动运行，用于做编译期准备
fn main() {
    // 仅在目标系统是 Windows 时写入 PE 版本资源
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        let version = env!("CARGO_PKG_VERSION");
        let internal_name = format!("zqinfoss-{version}-windows-amd64-portable");
        let original_filename = format!("{internal_name}.exe");
        res.set("ProductName", "zqinfoss");
        res.set("FileDescription", "Steam 游戏链接查询与转换工具");
        res.set("InternalName", &internal_name);
        res.set("OriginalFilename", &original_filename);
        res.compile().expect("写入 Windows exe 版本信息失败");
    }
}
