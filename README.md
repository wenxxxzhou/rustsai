简体中文 | [ENG](./docs/README_en.md)

___

# rustsai

> 我很高兴能利用 AI 编写出一些脚本。我由衷感谢那些不断突破科学边界的人类们。当然，也要感谢这些「机器？」本身。
>
> README 的大部分文本由 [Gemini](https://deepmind.google/models/gemini/ "deepmind.google") 或 [Hy-MT](https://github.com/Tencent-Hunyuan/Hy-MT "github") 翻译。

___

## _prop\edl2srt

- 这是一个使 PR 的 EDL 转换为标准 SRT 的 RUST 程序；
- 或许还兼容其他程序输出的 EDL 文件；
- 构建 `cargo build --release`；
- 查看说明 `.\target\release\edl2srt.exe --help`；
  - 或 `cargo run --release -- --help`；
- 运行 `.\target\release\edl2srt.exe <参数>`；

___

## _prop\WhisperLiveKitp

- 这是 [WhisperLiveKitp](https://github.com/QuentinFuxa/WhisperLiveKit/pkgs/container/whisperlivekit "GitHub Packages") 的 docker 执行命令；

___

## _prop\zqinfoss

- 一个用于解析 Steam 游戏链接，自动生成 SteamDB 与 HowLongToBeat 查询链接的 Rust 便携命令行工具（当前 `v1.2.0`，Windows exe 文件属性内置版本信息）；
- 遇到中文、日语、韩文、西里尔字母、阿拉伯文、泰文等非拉丁文字的游戏名链接时，会自动跳过 URL slug 并向 Steam API 请求英文名（`&l=english`），避免 HowLongToBeat 查询失败；
- 完全便携的单文件缓存：仅在真正需要保存新记录时，于 `exe` 同级目录生成 `ge-mu-info-list.json`（不建多余目录，也不在其他位置写入任何文件；删完最后一条记录时会自动删掉文件）；
- 构建 `cargo build --release`；
- 查看说明 `.\target\release\zqinfoss.exe --help`；
  - 或 `cargo run --release -- --help`；
- 查看版本 `.\target\release\zqinfoss.exe -V`（或 `--version`）；
- 命令行直查 `.\target\release\zqinfoss.exe "<Steam游戏链接>" [自定义缓存路径]`；
- 或下载 EXE 后双击运行（交互模式）：
  - 简单开始：在 Steam 客户端左上角复制游戏链接，直接粘贴进窗口并回车即可查询；
  - 管理记录：`cache list` 查看、`cache remove <appid>` 删除单条、`cache clear` 直接删掉缓存文件；
  - 切换路径：`setpath` 临时修改缓存位置；
  - 退出程序：输入 `ttt`；
