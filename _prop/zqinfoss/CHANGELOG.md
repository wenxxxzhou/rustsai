# Changelog

本项目所有重要变更都会记录在此文件中。

格式基于 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，
版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [Unreleased]

## [zqinfoss-1.2.0-windows-amd64-portable] - 2027/01/01 10:01:36

### AI

- Gemini-Helium

### Added

- 在 Windows `exe` 文件属性中嵌入版本信息（通过 `build.rs` 与 `winresource`），支持 `-V` / `--version` 命令行参数查看版本，并在帮助与交互标题中同步显示 `zqinfoss-1.2.0-windows-amd64-portable` 与 `v1.2.0`。
- 新增非拉丁字符（中文、日语、韩文、西里尔、阿拉伯、泰文等）检测，自动跳过非英文 URL slug 并请求 Steam API 英文名（`&l=english`）以修复 HowLongToBeat 查询失败问题。
- 交互模式支持直接使用 `cache list` / `cache remove <appid>` / `cache clear` 指令，并复用同一个 HTTP 客户端与内存缓存。

### Changes

- 统一发布命名模式为 `zqinfoss-1.2.0-windows-amd64-portable.exe`（通过 `Cargo.toml` 的 `[[bin]]` 直接输出，不生成多余副本）。
- 改为完全便携的单文件缓存：默认位置调整为 `<exe同级目录>/ge-mu-info-list.json`，移除 `caches/` 子目录及回退到当前工作目录的逻辑。
- 重写 `help` 帮助文案，表述更口语直白；交互模式退出指令由 `exit` 改为 `ttt`（忽略大小写）。
- 精简 `Cargo.toml` 中 `tokio` 依赖特性（由 `full` 裁剪为 `rt`、`macros`、`fs`、`time`），并使用 `spawn_blocking` 处理重试交互。
- 在 `Cargo.toml` 与 `src/main.rs` 中补充适合 Rust 初学者的中文学习注释。

### Fixed

- 移除 `load_cache` 中读取前无条件建目录的行为；`cache remove` 移除最后一条记录时直接删除文件，避免残留空目录或 `{}` 空文件。
- 修复 URL 解析未截断 `#` 锚点、域名校验过宽、连续空格未完全折叠及双重百分号编码问题。
- 补齐缓存 JSON 损坏与 Steam API 非 2xx 状态码的警告提示。

## [zqinfoss-v1.1.0] - 2026/07/13 16:47:01

### AI

- GLM-5.2

### Changes

- 宽松识别非法链接
- 更新依赖

## [zqinfoss-v1.0.0] - 2026/07/13 16:07:18

### AI

- GLM-5.2

### Added

- 一个用于解析 Steam 游戏链接，自动获取游戏名并生成 SteamDB 与 HLTB 查询链接的命令行工具，内置本地缓存以优化查询速度。
