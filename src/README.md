# 引擎源码

写剧情只需要改根目录的 `story.txt` 和 `routes/`，换图片去 `assets/`。

开发时，`main.rs` 管播放和绘制，`controls.rs` 管工具栏与菜单，`studio.rs` 管创作面板，`script.rs` 解析剧本，`background.rs` 管背景预览，`theme.rs` 读取主题。

在根目录运行 `cargo test --locked` 和 `cargo test --locked --features creator`。其中 `playback_tests.rs` 通过 egui 事件验证玩家操作和创作面板。音频设备测试需要加 `-- --include-ignored`。

`music.rs` 管 MP3，`package.rs` 负责发布包。先运行 `cargo build --release --locked` 把产物复制到根目录，再运行 `cargo build --release --locked --features creator` 把第二次产物复制为根目录的 creator.exe。两次构建输出同名，请分别复制。
