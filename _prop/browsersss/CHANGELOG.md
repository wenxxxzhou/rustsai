# Changelog

本项目所有重要变更都会记录在此文件中。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [browsersss-v0.2.0] - 2027/01/02

### AI

- Gemini-Helium

### Added

- 在 `src/main.rs` 新增「指南模块」（`GUIDE_TEXT` 纯文本说明与完整中文学习注释）
- 双击 `browsersss.exe` 改为弹出纯裸 Win32 暗色管理窗口，提供「注册默认浏览器 / 使用指南 / 删除注册表」3 个入口
- 支持通过 `EnumFontFamiliesExW` 自动检测本地等宽字体：英文优先 `JetBrains Mono`，回退 `Consolas`，中文固定 `Microsoft YaHei UI`
- 使用 `UpdateLayeredWindow` 实现 `#000000 86%` 背景与 iOS `60%` 平滑超椭圆（Squircle）圆角，完全脱离系统「透明效果」开关依赖
- 指南窗口说明中新增右键关闭行为与「二、进程生命周期与占用」章节

### Changes

- 统一弹窗、管理窗与指南窗的 Figma 比例字号：顶部链接 `13px` 斜体、复制反馈 `C!` `17px` 斜体、普通行 `17px`（中文 `16px`）、悬停行 `25px`（中文 `23px`），指南标题 `25px` 加粗 / 正文 `17px`
- 移除所有窗口与悬停胶囊描边，改为左→右渐隐半透明白渐变胶囊，移除顶部复制图标并改为 `800ms` 的 `C!` 斜体反馈
- 顶部悬停/`C!` 胶囊左边缘对齐序号 `1`，链接与 `C!` 文本左边缘对齐浏览器图标左边缘
- 统一悬停与非悬停状态下浏览器图标与名称的间距（`icon_x = pill_left`，`text_left = icon_x + icon_size + state.scale(7)`）
- `PrivateExtractIconsW` 升级为 `64×64` 高清图标提取（失败回退 `ExtractIconExW`）
- 指南窗启用离屏双缓冲消除滚动闪烁；`build.rs` 内嵌 Windows 10/11 清单避免程序兼容性助手误报

### Fixed

- 修复弹窗内右键关闭时 `WM_RBUTTONUP` 泄漏到下层窗口触发他人右键菜单的问题（三个窗口统一在 `WM_RBUTTONDOWN` 吞掉消息并在 `WM_RBUTTONUP` 销毁窗口）
- 修复 `to_wide` 末尾 `\0` 导致 `DrawTextW` 显示方块 `▯` 的问题（新增 `to_wide_no_nul`）
- 修复 ClearType alpha 合成取最大值导致字体笔画发粗的问题（改为 RGB 平均值）
- 修复鼠标移出列表或窗口后悬停高亮未及时清除的问题（`selected` 改为 `Option<usize>`）

## [browsersss-v0.1.0] - 2027/01/02

### Added

- 新建 `browsersss` 纯裸 Win32（`windows` crate）默认浏览器选择中间件项目
- 支持 `--register` / `--unregister` 在当前用户 `HKCU` 独立命名空间安全注册与清理 `http`/`https` 处理器
- 自动扫描 `StartMenuInternet` 枚举已安装浏览器并提取图标，防自身循环调用
- 在 `.exe` 同目录读取 `browsersss.json`（首次运行自动生成默认模板），绝不向其他路径写文件
- 实现纯 GDI 软绘、零后台常驻、高 DPI 自适应、支持鼠标点选 / 数字键 `1-9` / `↑↓+Enter` / `Esc` / 失焦关闭的悬浮选择器
