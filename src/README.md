# 引擎源码

写剧情只需要改根目录的 `story.txt` 和 `routes/`，换图片去 `assets/`。

开发时，`main.rs` 管播放和绘制，`controls.rs` 管工具栏与菜单，`studio.rs` 管创作面板，`script.rs` 解析剧本，`background.rs` 管背景预览，`theme.rs` 读取主题。

在根目录运行 `cargo test --locked` 和 `cargo test --locked --features creator`。其中 `playback_tests.rs` 通过 egui 事件验证玩家操作和创作面板。音频设备测试需要加 `-- --include-ignored`。

`music.rs` 管 MP3，`package.rs` 负责发布包。

## Windows 构建

安装 Rust 稳定版及匹配的编译工具。如果使用 MSVC 工具链，请安装 Visual Studio Build Tools 中的「使用 C++ 的桌面开发」。在仓库根目录打开 PowerShell，运行 `.\build.bat`。

脚本分别构建试玩程序 `rust-galgame-engine.exe` 和工作台 `creator.exe`，把它们放在根目录。请保留这两个本地文件，导出时会用到。修改 Rust 源码后重新构建即可。

用工作台导出玩家版，或运行 `.\creator.exe --export 玩家版-1 | Out-String`。目标目录必须尚未创建。将导出的整个目录压缩后分发，EXE、导出目录和游戏 ZIP 都留在本地。
