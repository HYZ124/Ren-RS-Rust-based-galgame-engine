# Rust Galgame Engine ★

玩家打开「玩家版/放学后的约定.exe」，按 M 选歌。将 MP3 放在该 EXE 旁的 assets/music/，再点击「刷新歌单」。默认不自动播放，点击曲名开始，关掉歌单继续听。按 B 回顾。

**以下 F1 和编辑操作仅在 creator.exe 中可用。** 本地试玩程序和导出程序均没有编辑面板。

一个比 Ren'Py 更简单粗暴、更流畅的视觉小说引擎。Rust + egui，单 exe，不装 Python。

## 设计原则：好用 · 简单 · 有条规

- 好用：入口剧本用 story.txt，支线可以分文件，UI 只改 theme.toml，素材只丢 assets/；F1 面板里当场改当场预览。
- 简单：一行一命令，常用命令见下面速查，不需要学编程。
- 有条规：命名、分支、素材、发布都有明文规则（docs/RULES.md），`--check` 和 F1 编辑器会自动提醒写错的地方。

UI 的态度（先说清楚）：引擎自带 UI 故意克制，只做对话框、名字文字、选项按钮、继续箭头这几样必需的东西，不堆装饰（默认连飘花瓣都关了）。背景、立绘、画面气氛全是创作者的，引擎只留一个干净的框给你发挥。想换风格改 theme.toml 的几个数就行（见 UI 一节）。

## 3 分钟开工

0. 新建自己的游戏：在本文件夹运行 `rust-galgame-engine.exe --new MyGame`，自动生成标准骨架（不会覆盖已有文件）；或直接改根目录的 story.txt 玩示例。
1. 双击 `creator.exe` 开始创作。`开始运行.bat` 用于体验玩家界面。
2. 改 `story.txt` 写你的剧本 —— 一行一命令，没有语法树
3. 按 `F1` 打开编辑器，从上到下依次是背景、界面主题和剧本。点「重载并预览」试读，点「保存入口剧本」写入文件。
4. 图片往 `assets/bg/`、`assets/chars/` 一丢就能用；没图也有内置渐变背景和占位角色，不挡开工

操作：空格 / 点击推进 · 打字机未显示完时再按一次直接显全 · `B` 回顾 · `F1` 编辑器 · `Esc` 关面板
顶部工具条：回顾 / UI编辑器 / 自动 / 跳过 / 保存 / 读取 / 重开

## 表情和故事线

双击 `开始运行.bat`，把鼠标移到 Yuki 或 Alice 身上，她会眨眼。移开恢复当前表情，点击仍按原规则推进。对话框、选项和回顾界面会遮挡触碰。PNG 透明区域不会触发。

- `char yuki normal left` 让角色上场。`face yuki shy` 只换表情，保持位置。角色不在场时忽略换脸。
- 在 `assets/chars/` 放入同画布、同位置的透明 PNG。示例有 normal、happy、shy、surprise、sad 和 touch。常规图优先找 `yuki_shy.png`，然后是 `yuki.png`、`yuki_normal.png`。
- 悬停依次尝试 `yuki_shy_touch.png`、`yuki_touch.png`，都没有就保留原图。换图后在 F1 点「重载并预览」。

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

实际示例见 [入口](story.txt) 和 [周末支线](routes/weekend.txt)。F1 文本框编辑的是入口，支线用文本编辑器改完保存，再点「重载并预览」。如果 F1 里没有未保存的改动，重载也会读取外部更新的入口文件。两边都改过时先复制编辑框里的文字，再重新打开游戏合并。展开「跳到故事线」可以从指定标签试读，保留当前场景和好感度，清空返回记录。需要验证完整流程时请从头播放。

## 基础剧本语法

```
# 这是注释

bg sunset                  换背景，也可直接写 bg 海边 黄昏.jpg
char yuki happy left       角色上场：id 表情 位置(left/center/right)
hide yuki                  角色下场

Yuki: 你好呀！              说话（名字: 台词）
这是一行旁白。              整行文字就是旁白

choice:                    选项，下面每行一个选项
  - 去图书馆 -> library    选项文字 -> 跳转到的 label
  - 回教室 -> classroom

label library:             标记点（选项和 jump 的落点）
jump ending                跳到某个 label

fav yuki +5                好感度 +5（-2 是减，=40 或 40 是设为，范围 0~100）
if yuki >= 30 -> good_end  好感度达标才跳到 good_end，不达标往下走
narrate 这是旁白。           旁白（整行没冒号的文字也是旁白）
```

注意：选项/分支走到岔路口记得写 `jump` 跳走，不然会顺着文件往下读到下一个分支（和 Ren'Py 一样的规则）。

## 对话、剧情路线、选项、好感度（讲解 + 例子）

### 对话怎么弄

    Yuki: 你好呀！今天的天气真好。
    Alice：嗯，我们去公园吧。
    narrate 放学后的教室，夕阳把窗边染成了橘色。

- 说话就是「名字 + 冒号 + 台词」，半角全角冒号都认；名字只是显示用，和 char 的 id 大小写不敏感（Yuki 对 yuki），高亮和好感度都认得。
- 旁白用 narrate 或整行没冒号的文字，不要写「旁白：……」（那会显示名字牌）。
- 一行一句，超过约 120 字就拆两行（体检会提醒）；# 开头是注释。
- 换表情/位置再写一遍 char 行，离场写 hide。没说话的角色会被压暗一点，是设计。

### 剧情路线怎么弄

引擎从上往下顺序读，只认两个岔路工具：label 是路标，jump 是传送。最重要的一条：分支写完必须 jump 跳走，否则会顺着文件滑进下一条分支，把所有路线连演一遍。

    choice:
      - 去图书馆 -> library
      - 去公园散步 -> park

    label library:
    bg library
    Yuki: 图书馆安静，适合看书。
    jump ending

    label park:
    bg park
    Yuki: 风好舒服！
    jump ending

    label ending:
    bg sunset
    narrate 不管选哪条，最后汇合到这里继续主线。

### 选项怎么弄

    choice:
      - 帮 Yuki 搬书 -> help_yuki
      - 先去买奶茶 -> buy_tea
      - 自己先回家 -> go_home

- 行首两空格 + 短横线 `-` + 文字 + `->` + label 名，格式固定，少空格或少箭头就报错到具体行。
- 目标 label 必须存在（写错 --check 直接报错）；至少 2 个选项，一个选项就是台词别套 choice。
- 玩家点选前剧情停在选项界面，点哪条跳哪条。

### 好感度怎么调（fav 与 if）

每个角色各一个数，0~100，没写过默认 0。三种写法：

    fav yuki +5      加 5（减写负数 fav yuki -2）
    fav yuki = 40    设为 40（写 fav yuki 40 也一样）

行为：自动夹在 0~100；变化时画面上方飘 `♥ yuki +5`，回顾里也记一条；存档带好感度；重开清零，初始值在开头写 fav 行。按 F1 后编辑器剧本区上方能只读看当前数值，边玩边调。

按好感度分路线（不满足就往下读）：

    if yuki >= 30 -> good_end
    narrate 好感度还不够，走普通线。
    jump normal_end

    label good_end:
    Yuki: 太好了，下次也一起玩吧！

运算符只有 < <= > >= == != 六个。设计经验：小选择 +1~+5、重要选择 +5~+10，别一次 +50；门槛定在「总分里认真选对大半能达到」处；fav 写在分支开头（选完结算），if 写在汇合点（结算后判定），顺序反了会判旧值。

完整可运行例子见 examples/full_example.txt（复制成 story.txt 就能跑）：开场双人对话 -> 三选一（搬书 +5 / 奶茶给 alice +4 / 自己回家）-> evening 汇合 -> if yuki >= 3 分好结局/普通结局 -> final 收尾。把里面的 bg 名、角色 id、台词换成你的，就是自己的第一章。

## 常见问题

- 背景没显示时，在 F1 点「打开背景文件夹」，确认图片放在这一层，再点「刷新图片」。立绘放在 assets/chars/，文件名与角色 id 对齐。
- 一次把所有分支都演了：分支结尾忘了 jump，补 `jump <汇合点>`。
- 好感度没飘字/没分路线：id 要和 char 小写 id 一致；if 必须在加分之后；F1 里看当前值对照调整。
- 角色是暗的：没在说话的角色自动压暗，是设计。
- 中文方块：Windows 下自动加载系统雅黑；缺字体先装系统字体再说。

## UI 模板（精细但好改）

自带一套完整 UI：名字文字、对话框、选项按钮、继续箭头、回顾、存档、结尾页。默认长相一句话：无边框、名字只是一行主色字、选项是和对话框同底色的平板按钮，画面只剩你的背景和立绘。
全部样式集中在 `theme.toml`（或 src/theme.rs），创作者改数值即可，不用碰绘制代码：

- `accent` 主色：名字文字、继续箭头、好感度飘字、结尾按钮都吃这个颜色
- `textbox_color` / `textbox_opacity` 对话框底色与透明度
- `textbox_height` / `textbox_margin` 对话框大小与边距
- `corner_radius` 全局圆角：一个滑杆换全套风格（方正 ↔ 圆润）
- `text_size` / `name_size` / `choice_size` 三档字号
- `typewriter_speed` 打字机速度（0 = 不打字直接全显）
- `dim_bg` 对话框压暗背景的程度
- `show_indicator` 继续箭头 / `show_petals` 飘落花瓣（默认关，不抢创作者的画面）/ `animations` 入场动画与背景淡化

改法二选一：游戏里 `F1` 拖滑杆（有 6 套一键预设）点保存；或直接改 theme.toml 里的数值重载。
成套主题放 `themes/*.toml`（已附 6 套），F1 面板会列出来点选加载。浅色底主题的正文颜色会自动切深色，保证可读。
改坏了不怕：读不到的键自动回默认值，不会崩。换风格的最小做法：只改 accent（主色）、corner_radius（圆角）、textbox_opacity（透明度）三项就够了，其余留白就是留给创作者的自己的美术。

## 素材（背景与立绘怎么放）

**换背景只用一个文件夹**。在要修改的场景按 F1，点「打开背景文件夹」，把图片放入 `assets/bg/`。点「刷新图片」，选文件名预览，满意后点「保存到当前场景」。点「取消预览」或关掉编辑器就会放弃预览。

保存会直接修改面板显示的主线或支线文件中的那一行 `bg`。之后会一直显示该图，直到遇到下一条 `bg`。如果需要在某句开始换景，先在它前面加一行 `bg sunset`，保存并重载剧本。没有图片时也能点选夕阳、夜晚等预设。

支持 PNG、JPG、JPEG 和 WebP，建议 16:9。可以直接写 `bg 海边 黄昏.jpg`，同名不同格式用扩展名区分。旧写法 `bg park` 仍会自动查找 park.png 等文件。

立绘放在 assets/chars/yuki.png，或带表情 assets/chars/yuki_happy.png（带表情优先）。建议透明底竖版 PNG。

没图也能开工：内置背景名 sunset / night / classroom / cafe / rain / park / library（中文别名也认），其余任意名字走默认紫色渐变；角色无图时是占位小人。内置表情名：happy、sad、shy、surprise、angry、wink、normal。

## 进阶（可选，不改代码只有这些）

- 存档：单槽位 `save1.txt`（idx + 背景 + 在场角色 + 好感度），纯文本可手改
- 好感度：`fav` 加减/设值（0~100）、`if` 按好感度分路线，变化时有飘字提示，F1 里能只读看当前值
- 自带：打字机、自动播放、跳过、回顾 Backlog、背景交叉淡化、角色淡入上滑、说话者高亮
- 中文字体：启动时自动加载系统字体（Windows 微软雅黑优先）

## 文件结构

```
Cargo.toml          依赖就两个：eframe(窗口+UI) + image(读图)
story.txt           示例剧本（改这个就能做游戏）
theme.toml          当前 UI 主题（F1 面板会写回这里）
themes/             主题库 .toml（F1 里点选加载）
templates/story.txt 新游戏剧本模板（--new 用的就是它）
examples/full_example.txt 完整例子（背景/对话/路线/选项/好感度全覆盖，可直接跑）
docs/RULES.md       创作者条规（命名/剧本/素材/UI/发布/代码）
assets/bg|chars/    素材目录
src/script.rs       剧本解析 + 条规检查 lint()（含 fav/if 好感度）
src/theme.rs        UI 模板结构 + 预设 + 存读
src/main.rs         运行时 + 界面绘制 + 编辑器 + --check/--new 工具
CHANGELOG.md        版本更新记录
开始运行.bat         一键启动
```

发行前保存所有改动，点创作者工作台顶部「导出玩家版」。只分发新导出的整个文件夹。game.pak 含剧本、主题、assets/bg 和 assets/chars 目录下的图片。音乐在 assets/music，玩家可以自己增删。发布包不包含创作工具或现有存档。
交付前运行 `rust-galgame-engine.exe --check story.txt`：先查语法（报错带行号），再查条规（未被指向的 label、到不了的代码、哑巴角色、命名不规范等问题会逐条 WARN）。发布条规见 docs/RULES.md 第五节。

## 和 Ren'Py 的区别（一句话版）

Ren'Py 是「用 Python 写游戏」；这个是「填空就能写故事 + 拖滑杆就能换皮」，先跑起来，再谈加功能。

版本 v0.3.1，更新记录见 CHANGELOG.md；完整条规见 docs/RULES.md；完整可跑例子见 examples/full_example.txt。
