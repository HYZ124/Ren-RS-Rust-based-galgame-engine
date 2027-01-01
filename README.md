# RenRS · 视觉小说引擎 / Visual Novel Engine

[中文入门](README_HOW_TO_USE.md) · [TXT 剧本教程](docs/剧本教程.md) · [数值与气泡教程](docs/数值教程.md) · [English guide](docs/guide.en.md) · [引擎架构与构建](src/README.md)

RenRS 是一款用 Rust 编写的轻量级视觉小说引擎，灵感来自 Ren'Py。你可以用纯文本写分支故事，在工作台预览场景，再导出独立运行的 Windows 游戏。仓库附带完整示例《放学后的约定》。

RenRS is a lightweight visual novel engine written in Rust and inspired by Ren'Py. Write branching stories in plain text, preview scenes in the editor, and export a standalone Windows game. The included sample, *An After-School Promise* (放学后的约定), shows how choices, dialogue, and character expressions work together.

## 中文快速上手

[离线互动教程](docs/RenRS-图解教程.html) · 作者可以[逐句指定配音](assets/voice/README.md)。按 **T** 开关配音，按 **Backspace** 回退。

主页默认只有「开始」，按回车也能进入故事。创作者可以在工作台的「主页」里换标题、选背景，或为番外添加入口。[主页设置教程](README_HOW_TO_USE.md#设置主页)

在工作台的「数值」页编辑 `values.ini`，给角色起数值名、设定结局条件和随机气泡。玩家按 **V** 查看数值。

**玩游戏**　完整解压玩家包，双击 `放学后的约定.exe`。点击或按空格继续，数字键 1–9 选分支，B 回顾，M 选歌，Esc 打开菜单存档或读档。[查看玩家说明](docs/玩家说明.txt)

**制作游戏**　仓库提供源码。已有两个 EXE 时直接从第 2 步开始。

1. **构建**　在 Windows 上安装 Rust 和[编译工具](src/README.md)，在仓库根目录打开 PowerShell，运行 `.\build.bat`。
2. **试写**　双击 `creator.exe`，在「剧本」里改一句台词，点「重载并预览」。按 F1 隐藏或显示工作台。
3. **试玩**　点「保存剧本」，双击「开始运行.bat」，检查每条路线。
4. **发布**　点「导出玩家版」，压缩新生成的整个编号文件夹，发给玩家。

[主线](story.txt) · [支线](routes/) · [角色演出示例](examples/characters.txt) · [背景](assets/bg/) · [立绘](assets/chars/) · [音乐](assets/music/) · [指令速查](docs/RULES.md)

## Quick start in English

Click **开始** or press Enter to begin. The **主页** tab lets creators change the title and background or add optional links to story labels.

Use the **数值** tab to define custom stats, conditional routes and floating phrases in `values.ini`. Press **V** in the game to view stats.

**Play** — Extract the entire game ZIP and double-click `放学后的约定.exe`. Click or press Space to advance, 1–9 to choose a route, B for history, M for music, and Esc to save or load from the menu.

**Create** — The repository contains source code. If you already have both executables, start at step 2. The editor and sample game use Chinese, so the [English guide](docs/guide.en.md) pairs each action with its on-screen label.

1. **Build** — Install Rust and the matching Windows build tools. Open PowerShell in the repository root and run `.\build.bat`.
2. **Edit** — Open `creator.exe`, change a line in **剧本** (Script), and click **重载并预览** (Reload and preview). Press F1 to toggle the editor.
3. **Test** — Click **保存剧本** (Save script), then run `开始运行.bat` to play through each route.
4. **Share** — Click **导出玩家版** (Export game). Zip the entire newly numbered folder and share the ZIP.

## 发布提示 / Release notes

导出会包含素材目录里的图片和 MP3，请先确认分发权限。玩家版没有编辑入口。`game.pak` 不加密，音乐保留在 `assets/music/`。MP3 播放仍有已知问题。

Check that you can distribute all images and MP3s in the asset folders. The player build has no editor. The `game.pak` archive is unencrypted, and music stays in `assets/music/`. MP3 playback has known issues.
