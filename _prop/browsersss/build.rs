// build.rs 会在编译主程序之前自动运行，用于做编译期准备
fn main() {
    // 仅在目标系统是 Windows 时写入 PE 版本资源与应用清单
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let mut res = winresource::WindowsResource::new();
        let version = env!("CARGO_PKG_VERSION");
        let internal_name = format!("browsersss-{version}-windows-amd64");
        let original_filename = format!("{internal_name}.exe");
        res.set("ProductName", "browsersss");
        res.set("FileDescription", "Windows 11 默认浏览器选择中间件");
        res.set("InternalName", &internal_name);
        res.set("OriginalFilename", &original_filename);

        // 内嵌 Windows 10/11 应用清单：声明 supportedOS 与 asInvoker 普通权限，
        // 避免 Windows 11「程序兼容性助手」把关闭弹窗后的程序误判为旧版安装程序。
        let manifest = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity version="1.0.0.0" processorArchitecture="*" name="browsersss" type="win32"/>
  <description>browsersss</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <!-- Windows 10 / Windows 11 -->
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
    </application>
  </compatibility>
</assembly>"#;
        res.set_manifest(manifest);

        res.compile().expect("写入 Windows exe 版本信息与清单失败");
    }
}
