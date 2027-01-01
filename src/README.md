# 引擎源码

写剧情只需要改根目录的 `story.txt` 和 `routes/`，换图片去 `assets/`。

`values.rs` 读取和校验 `values.ini`，在进入标签时结算数值或跳转，并提供工作台编辑页和玩家查看窗口。`reactions.rs` 根据在场角色、表情和鼠标位置绘制气泡与数值变化。配置随 `game.pak` 分发，当前值随存档保存。

## 一句剧本怎样变成画面

以 `face yuki happy` 为例，按下面的顺序读代码就能跟到画面变化。

1. [script.rs](script.rs) 展开支线，把每行指令转成一个步骤。这一行对应 `Step::Face`。解析时还会记录每个标签在哪一步，方便选项跳转。
2. [main.rs](main.rs) 的 `apply_until_text` 按顺序执行步骤，更新场上 Yuki 的表情。遇到台词或选项就停下，等待玩家操作。
3. 同一文件的 `render` 读取当前状态，找到 `yuki_happy.png` 并绘制。悬停时临时显示触碰图，移开后仍然是笑脸。

## 其他功能在哪儿

`script.rs` 把 voice 文件名绑定到下一句的步骤编号。`voice.rs` 在后台播放对应 MP3，自动翻页等到配音完成再计时。没有配音时不启动音频线程。`rewind.rs` 在离开台词和选项之前保留最多 100 个状态，回退直接还原角色、背景、数值和调用栈，并截断回顾。

| 功能 | 源码 |
| --- | --- |
| 主页 | [home.rs](home.rs) 负责主页预览、按钮校验和 home.ini 存读。点击入口后才开始玩家剧情。 |
| 角色 | [characters.rs](characters.rs) 管角色状态、走位、显示名、镜像和角色素材预览。 |
| 图片加载 | [images.rs](images.rs) 在后台提前解码后续背景、表情和触碰图，按帧上传。刷新素材时丢弃旧任务结果，缓存超过预算后优先释放近期未使用的图片和触碰轮廓。 |
| 玩家操作 | [controls.rs](controls.rs) 处理工具栏和菜单，[music.rs](music.rs) 播放歌单。存读档在 [main.rs](main.rs)。 |
| 创作和预览 | [studio.rs](studio.rs) 组织工作台，[background.rs](background.rs) 选图和换景，[theme.rs](theme.rs) 读写样式。 |
| 导出与加载 | [package.rs](package.rs) 将展开后的剧本、数值配置、样式和图片写进 `game.pak`，单独复制 MP3。玩家程序从包里加载内容。 |
| 回归测试 | [playback_tests.rs](playback_tests.rs) 模拟鼠标和键盘操作。各模块的测试也放在对应源码里。 |

## Windows 构建

安装 Rust 稳定版及匹配的编译工具。如果使用 MSVC 工具链，请安装 Visual Studio Build Tools 中的「使用 C++ 的桌面开发」。在仓库根目录打开 PowerShell，运行 `.\build.bat`。

脚本分别构建试玩程序 `rust-galgame-engine.exe` 和工作台 `creator.exe`，把它们放在根目录。请保留这两个本地文件，导出时会用到。修改 Rust 源码后重新构建即可。

两个程序共用同一套播放代码。默认构建生成玩家程序，加上 `--features creator` 会启用工作台。分别运行 `cargo test --locked` 和 `cargo test --locked --features creator` 测试两个版本。有音频设备时可在命令末尾加 `-- --include-ignored` 测试实际播放。

用工作台导出玩家版，或运行 `.\creator.exe --export 玩家版-1 | Out-String`。目标目录必须尚未创建。将导出的整个目录压缩后分发，EXE、导出目录和游戏 ZIP 都留在本地。

## 复测卡顿

在根目录单独运行以下命令，避免其他测试同时抢占 CPU。

```powershell
cargo test --locked --release scene_timings -- --ignored --nocapture
cargo test --locked --release --features creator studio_home_reuses -- --nocapture
```

第一项用导出的示例包对比立即开始和在主页多等 450 毫秒，记录开场、触碰、换景和稳定画面的界面线程耗时。该计时包括 egui 绘制准备，未计入显卡上传、显示和后台任务。第二项检查工作台主页连续绘制时是否重复加载背景，以及手动刷新是否生效。
