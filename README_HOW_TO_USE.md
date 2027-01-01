# RenRS 上手指南

第一次写剧情可以先看 [TXT 剧本教程](docs/剧本教程.md)。想给选择加分、解锁结局或让人物冒出短句，打开「数值」页，按 [数值与气泡教程](docs/数值教程.md) 编辑 `values.ini`。游戏中按 V 查看。

[返回首页](README.md) · [English guide](docs/guide.en.md) · [指令速查](docs/RULES.md)

跟着《放学后的约定》改一句台词、做两个选项，再导出自己的游戏。写故事不需要懂 Rust。

### 逐句配音和回退

把录好的 MP3 放到 `assets/voice/`。工作台打开「剧本 → 逐句配音」，点文件名复制指令，粘贴到对应台词的上一行，保存并重载。

```text
voice 小雪01.mp3
yuki[shy]: 这是给你的。
她低下头。
voice 小雪02.mp3
yuki: 别现在打开呀。
```

两句分别播放对应录音，中间的旁白保持安静。旁白也可单独指定。没配音的句子无需标记。导出会把用到的 MP3 放进 `game.pak`。引用的文件找不到时，请补齐录音或删除对应的 voice 行再导出。玩家按 **T** 开关配音，歌单独立播放。

点「回退」或按 **Backspace** 回到上一句，回到选项时可以改选。画面、分数和回顾记录会一起还原。最近 100 步只保存在本次阅读中，读档、重载或重新开始会清空。工作台很窄时在菜单里找回退。编辑文字时先离开输入框再用快捷键。

## 1. 先看你手里有什么

| 拿到的文件 | 怎么开始 |
| --- | --- |
| 玩家 ZIP | 完整解压到可写目录，双击 `放学后的约定.exe`。保留旁边的 `game.pak` 和 `assets/`。 |
| 仓库源码 | 先按[构建说明](src/README.md)安装 Rust 和编译工具。在有 `Cargo.toml` 的文件夹打开 PowerShell，运行 `.\build.bat`。首次构建需要联网。 |
| 已有两个 EXE | 双击 `creator.exe` 打开工作台。保留同目录的 `rust-galgame-engine.exe`，试玩和导出都会用到它。 |

**只想玩游戏**　在主页点「开始」或按回车。进入故事后点击画面、按空格或回车推进，遇到选项就点击。想接着上次玩，按 Esc 选「读档」。开始新游戏不会覆盖原存档。详见[玩家说明](docs/玩家说明.txt)。

**第一次改台词**

1. 打开工作台的「剧本」，找到「天空好漂亮」，改成「晚霞像不像草莓糖？」。
2. 点「重载并预览」，按 F1 收起工作台，推进到 Yuki 的第一句台词，看看修改是否生效。
3. 再按 F1，点「保存剧本」。双击「开始运行.bat」，用玩家界面检查保存后的效果。

## 2. 看懂项目

### 设置主页

打开工作台的「主页」，填写游戏标题，选择 `assets/bg/` 里的背景，点「保存主页」。如果图片上已经有标题，就把标题栏留空。左侧可以直接点「开始」试读，按 F1 回到工作台。

默认只有「开始」。如果想加「番外」，在主线的 `end` 后面写下面三行，保存并重载剧本。

```txt
label bonus:
    那天放学以后，我们又在图书馆见面了。
    end
```

回到「主页」点「添加按钮」，填写「番外」，选择 `bonus`，保存主页。「番外」会从这个标签独立开始，跳过主线开场。需要的人物和背景请在该段内安排。主页保存在 [home.ini](home.ini)，导出后随 `game.pak` 分发。

### 文件关系

```text
story.txt 主线 ── include ── routes/ 支线
         ↓
   引擎按行读剧本 ← values.ini 数值、分支条件和气泡
         ↓       ← assets/bg/ 背景、assets/chars/ 立绘、theme.toml 样式
         ↓
   工作台预览 → 保存 → 导出玩家版
                         ├─ 游戏 EXE       播放剧情
                         ├─ game.pak       主页、剧本、数值、图片和样式
                         ├─ assets/music/  可自由换歌的 MP3
                         └─ 游戏说明和许可说明
```

**改动在哪儿生效？** 预览可以看到编辑框里还没保存的内容。试玩读取磁盘上已保存的文件。导出会生成独立副本，改完原项目要重新导出。

## 3. 写一个有选择的故事

临时试读时，原项目的 `values.ini` 仍会生效。缺少原有标签的提醒不影响试读。如果决定保留这个新故事，请在「数值」页删掉无关的规则或换成新标签，再保存导出。

先保存你想保留的改动。把「剧本」编辑框里的内容临时换成下面整段，点「重载并预览」。只想试读这段示例时，不要点保存，退出并重新启动 `creator.exe` 就能恢复上次保存的剧本。

```text
label start:
    bg sunset
    char yuki normal left
    放学铃响了。
    Yuki: 要一起去公园吗？
    menu:
        "一起去":
            jump park
        "明天再约":
            jump goodbye

label park:
    bg park
    face yuki happy
    Yuki: 走吧，我知道一条小路！
    jump goodbye

label goodbye:
    Yuki: 明天见！
    end
```

每行写一句台词、旁白或指令。保留选项的缩进。`label` 给段落起名，`jump` 跳过去，`end` 结束故事。选「一起去」会先到公园再道别，选「明天再约」会直接道别。

**想让两条线共用一段剧情？** 看示例的[主线](story.txt)和[周末支线](routes/weekend.txt)。主线末尾用 `include routes/weekend.txt` 读入支线。图书馆和公园都用 `call bookmark` 插入送书签的情节，遇到 `return` 就回到各自调用处的下一行。

工作台「剧本」页只改主线。支线用文本编辑器保存，再回到工作台点「重载并预览」。展开「跳到故事线」可以直接试读某段。试跑[完整示例](examples/full_example.txt)时，请一起复制[配套数值](examples/full_example.values.ini)。

## 4. 让角色动起来

想让角色吓一跳或害羞地轻颤，在台词前加一行 `shake yuki panic` 或 `shake yuki shy`。工作台「角色」页可以预览并复制。[动作教程](docs/剧本教程.md) · [可运行示例](examples/shake.txt)

在「角色」页选人物和表情，鼠标移到预览图上试试触碰效果。选好位置和镜像后，点「复制上场」，切回「剧本」粘贴。这里的预览不会改动剧情。

```text
role yuki 小雪 #e3caff
char yuki normal left
yuki: 看这里！
move yuki center
yuki[happy]: 找到你了。
end
```

`role` 给角色设置显示名和可选的名字颜色，整个项目只需定义一次。文件名和指令仍用 `yuki`。上面两句之间，小雪会从左侧走到中央，换成笑脸。旧写法 `face yuki happy` 也能用。

写 `mirror yuki on` 水平翻转立绘，写 `touch yuki off` 暂停触碰换图。用 `off` 关闭镜像、`on` 恢复触碰。角色离场后重新上场会恢复默认设置。详见[角色示例](examples/characters.txt)。

## 5. 换素材

| 想改什么 | 怎么做 |
| --- | --- |
| [背景](assets/bg/) | 把横图放在这一层。写 `bg park` 就能加载 `park.png`。也可以在「背景」点「刷新图片」，选图后点「保存到当前场景」。 |
| [人物](assets/chars/) | `char yuki normal left` 让 `yuki_normal.png` 在左边出场。`face yuki happy` 换成 `yuki_happy.png`，`hide yuki` 让她离场。 |
| 鼠标触碰 | 放入同尺寸、同位置的透明 PNG `yuki_touch.png`。鼠标移开会恢复当前表情。想只给笑脸配触碰图，就用 `yuki_happy_touch.png`。 |
| [音乐](assets/music/) | 按 M 打开歌单，点「打开音乐文件夹」。放入 MP3 后点「刷新歌单」，再点歌名播放。按文件名排序，可用 01、02 开头。 |
| [对话框](theme.toml) | 在「样式」里选[主题](themes/)、调字号和颜色，点「保存样式」。 |

## 6. 检查和发布

1. 保存改动，在仓库根目录运行 `.\creator.exe --check story.txt | Out-String`。根据提示的文件名和行号修改，再从头试玩每个选项。
2. 确认素材目录只放了可以分发的文件。导出会包含目录里未被剧本引用的图片和 MP3。`game.pak` 用于归档，不提供加密。
3. 点「导出玩家版」，压缩新生成的整个编号文件夹。把 ZIP 解压到另一处测试存档、读档和播放音乐，分发原 ZIP，避免带上自己的 `assets/save1.txt`。

## 从零开始写自己的游戏

在仓库根目录运行以下两行，示例项目会保留。新项目使用[空白模板](templates/story.txt)，自己的素材放到 `MyGame/assets/`。

```powershell
.\creator.exe --new MyGame | Out-String
.\creator.exe MyGame/story.txt
```

以后重新打开项目只需运行第二行。检查新项目用 `.\creator.exe --check MyGame/story.txt | Out-String`。试玩新项目用 `.\rust-galgame-engine.exe MyGame/story.txt`，根目录的「开始运行.bat」始终打开仓库示例。

想了解程序怎样执行这些指令，继续看[引擎源码导读](src/README.md)。
