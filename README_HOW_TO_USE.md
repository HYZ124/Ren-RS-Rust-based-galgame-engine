# 放学后的约定 · 创作指南

这个 Rust 视觉小说引擎用纯文本写故事。主线在 [story.txt](story.txt)，示例的三个分支在 [routes/weekend.txt](routes/weekend.txt)。玩家只需要解压整个发布包，双击「放学后的约定.exe」。游戏操作见[玩家说明](docs/玩家说明.txt)。

## 第一次创作

使用源码时先按[构建说明](src/README.md)运行 `.\build.bat`。双击生成的 `creator.exe`，按 F1 隐藏或显示右侧工作台。

| 想做什么 | 在哪里操作 |
| --- | --- |
| 写台词、试读分支 | 「剧本」里编辑主线，点「重载并预览」。展开「跳到故事线」可试读指定段落。确认后点「保存剧本」。 |
| 换背景 | 在目标场景打开「背景」，点图片预览，再点「保存到当前场景」。 |
| 调整对话框 | 在「样式」里选预设或调整颜色、字号和边距，点「保存样式」。 |
| 体验玩家视角 | 保存后双击「开始运行.bat」。点击或按空格推进，B 回顾，M 选歌，Esc 开关菜单。 |
| 交给玩家 | 保存所有改动，点工作台右上角「导出玩家版」。每次都会生成新的编号文件夹。 |

## 新建一个独立项目

在项目根目录的 PowerShell 里运行以下两行。已存在的剧本不会被覆盖。

```powershell
.\creator.exe --new MyGame | Out-String
.\creator.exe MyGame/story.txt
```

保留根目录的 `creator.exe` 和 `rust-galgame-engine.exe`，导出时会用到这两个程序。

## 表情和故事线

双击 `开始运行.bat`，把鼠标移到 Yuki 或 Alice 身上，会切换到触碰表情。移开恢复当前表情，点击仍按原规则推进。对话框、选项和回顾界面会遮挡触碰。PNG 透明区域不会触发。

- `char yuki normal left` 让角色上场。`face yuki shy` 只换表情，保持位置。角色不在场时忽略换脸。
- 在 `assets/chars/` 放入同画布、同位置的透明 PNG。示例有 normal、happy、shy、surprise、sad 和 touch。常规图优先找 `yuki_shy.png`，然后是 `yuki.png`、`yuki_normal.png`。
- 悬停依次尝试 `yuki_shy_touch.png`、`yuki_touch.png`，都没有就保留原图。换图后在工作台的「剧本」里点「重载并预览」。

下面是可以直接运行的单文件写法。选项标题缩进一层，紧接着再缩进一层写一条 jump。每条路线的正文写在对应的 label 下。

```text
label start:
    char yuki normal left
    menu:
        "看看书签":
            jump library
        "直接回家":
            jump home

label library:
    call memory
    Yuki: 这枚书签我一直留着。
    jump home

label home:
    Yuki: 明天见。
    end

label memory:
    face yuki shy
    那是去年春天的事了。
    return
```

`jump` 直接跳转。`call` 记下下一行，遇到 `return` 就回到那里，支持嵌套和中途存档。没有调用者时 `return` 结束故事。`end` 直接结束全剧。背景、立绘和好感度会延续。改动剧本结构后建议重开，旧存档依赖指令位置。

想拆文件，可以把上例从 `label memory:` 起的内容剪切到 `routes/memory.txt`，原处写 `include routes/memory.txt`。只有入口剧本可以引入文件，路径相对于入口文件。所有标签共享名字，按引入顺序执行，记得用 jump、return 或 end 收尾。

实际示例见 [入口](story.txt) 和 [周末支线](routes/weekend.txt)。「剧本」文本框编辑的是入口，支线用文本编辑器改完保存，再点「重载并预览」。如果工作台里没有未保存的改动，重载也会读取外部更新的入口文件。两边都改过时先复制编辑框里的文字，再重新打开游戏合并。展开「跳到故事线」可以从指定标签试读，保留当前场景和好感度，清空返回记录。需要验证完整流程时请从头播放。

## 对话与好感度

- 每行写一句台词，例如 `Yuki: 明天见！`。一行普通文字就是旁白。旁白里有冒号时在前面写 `narrate `。
- 用 `hide yuki` 让人物离开。用 `char yuki happy right` 在右侧重新出场。
- `fav yuki +5` 增加好感度，`fav yuki -2` 减少，`fav yuki = 40` 指定数值。好感度范围是 0 到 100。
- `if yuki >= 30 -> good_end` 表示达到 30 时跳到 `label good_end:`，否则继续下一行。
- 简写选项也可以用 `choice:`。示例见 [完整剧本](examples/full_example.txt)，更多命令见[速查表](docs/RULES.md)。

## 背景和音乐

所有背景图放在 [assets/bg/](assets/bg/) 这一层。支持 PNG、JPG、JPEG 和 WebP。画面会等比填满窗口，边缘可能裁切，重要内容尽量放在中间。

- 可写 `bg park` 或 `bg 海边 黄昏.jpg`。同名不同格式建议写扩展名。
- 添加图片后，在「背景」点「刷新图片」。点文件名只预览，点「保存到当前场景」会改动主线或支线里当前生效的那一行 `bg`。先保存剧本并重载，避免覆盖外部修改。
- 想从某句台词开始换景，在它上面加一行 `bg sunset`，保存并重载，再到该场景选图。
- 原创音乐和你有权分发的 MP3 都可以放在 [assets/music/](assets/music/)。文件按名称排序。玩家也能在自己解压的游戏目录里增减歌曲。

## 样式

工作台的「样式」提供六套预设。「本地主题」会列出 [themes/](themes/) 下的 `.toml` 文件。点「保存样式」写入项目的 `theme.toml`，点「恢复已保存的样式」放弃未保存的改动。也可以直接改文件。

- `accent` 控制说话人名字、继续箭头、好感度提示和结尾按钮的颜色
- `textbox_color` / `textbox_opacity` 对话框底色与透明度
- `textbox_height` / `textbox_margin` 对话框大小与边距
- `corner_radius` 控制对话框和选项的圆角
- `text_size` / `name_size` / `choice_size` 三档字号
- `typewriter_speed` 打字机速度（0 = 不打字直接全显）
- `dim_bg` 对话框压暗背景的程度
- `show_indicator` 继续箭头 / `show_petals` 飘落花瓣（默认关，不抢创作者的画面）/ `animations` 入场动画与背景淡化

## 发布前检查

1. 在项目目录用 PowerShell 运行 `.\creator.exe --check story.txt | Out-String`。核对脚本的报错和提醒。再从头走一遍每个选项，确认图片、音乐和结尾正确。
2. 确认三个素材文件夹里只放了准备发布的图片和 MP3。导出会打包这几个目录里的所有支持格式的素材，包括剧本里没有引用的文件。
3. 在工作台导出并压缩新生成的整个文件夹。玩家程序读取同目录的 `game.pak`。包里有展开的剧情、样式和图片，不提供加密或防篡改。音乐留在包外，玩家可以自己换歌。
4. 将 ZIP 解压到新的可写目录试听、存档、读档。只分发未试玩过的干净压缩包，不要夹带个人存档 `save1.txt`。

[发布清单](docs/RULES.md) · [源码与构建](src/README.md) · [更新记录](CHANGELOG.md)
