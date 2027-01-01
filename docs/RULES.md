# 创作者条规 ★ 好用 · 简单 · 有条规

引擎只有三条总原则，违反任何一条先停下来改条规，别绕：

1. 好用：不用开文件找半天。剧本入口是 story.txt，支线可拆到 routes/，UI 只改 theme.toml，素材只丢 assets/。
2. 简单：一行一命令。不会的东西（变量、函数、表达式）默认没有，需要时再加一小步。
3. 有条规：名字好对上、分支能走通、发布前体检。下面是具体条文，`--check` 会自动提醒其中一部分。

## 剧本命令速查

初次使用请看 [TXT 剧本教程](剧本教程.md)。新项目把加减分、结局条件和随机气泡写在 [values.ini](数值教程.md)。

    bg <名字>                 换背景
    role yuki 小雪 #e3caff    全剧显示名和可选的名字颜色
    char <id> <表情> <位置>    角色上场（left / center / right）
    face <id> <表情>           原地换表情
    voice 小雪01.mp3          给下一句配音，文件放 assets/voice/（可选）
    yuki[happy]: 明天见！      换表情并说话
    move yuki center          移到中央，关闭动画时直接到位
    shake yuki panic          惊恐急抖，也可写 shake yuki 惊恐
    shake yuki shy            脸红轻颤，也可写 shake yuki 脸红
    shake yuki off            提前停下，默认一次播完自动停
    mirror yuki on            水平翻转立绘，off 恢复
    touch yuki off            暂停触碰反应，on 恢复
    menu:                     缩进写 "选项":，下一行再缩进写 jump 标签
    call <名>                  插入一段剧情
    return                    回到 call 的下一行，没有调用者时结束
    end                       结束全剧
    include routes/文件.txt    在入口剧本引入支线
    hide <id>                 角色下场
    名字: 台词                 说话（也支持全角冒号 名字：台词）
    narrate 文字               旁白（没名字牌）；整行没冒号的文字也是旁白
    choice:                    选项，下面每行：  - 文字 -> label名
    label <名>:                标记点（跳转落点）
    jump <名>                  跳到标记点
    # 开头是注释，空行忽略

## 一、命名条规（对不上 = 素材读不到、分支跳错）

- label、角色 id、立绘文件名：一律小写蛇形 `a-z0-9_`，如 `route_left`、`yuki_happy`、`school_gate`。
- 角色 id 和台词里的名字大小写不强制（Yuki 认作 yuki），但文件对齐以 id 为准：`assets/chars/yuki.png`。
- 同一个东西只有一个名字：别混用 `Yuki` / `小雪` / `yuki` 指同一个人，改名就全文改。

## 二、剧本条规

- 一行一命令，一句台词一行；超过 120 字就拆行（体检会提醒）。
- 分支要收口：每条选项分支走到结尾写 `jump` 跳到汇合的 label，也可以用 `return` 返回调用处或用 `end` 结束。
- label 只做落点：除入口以外，没有 jump/choice/menu/if/call 指向的 label 基本是写错或死代码（体检会提醒）。
- jump/choice 之后到下一个 label 之前的行是到不了的，体检第一处会报。
- 角色先上场后说话，离场写 hide；上场却从不说话的角色，体检会问是不是忘了写台词。
- choice 至少两个选项；只有一个选项就是台词，别套 choice。
- 在 `values.ini` 的角色段内定义 `好感度 = 0`，再写 `at park 好感度 +5`。旧剧本仍支持 `fav yuki +5` 和 `if yuki >= 30 -> happy`，请避免重复加分。

## 三、素材条规

- 所有背景图放在 `assets/bg/` 这一层。在 creator.exe 的「背景」页选图，或写 `bg 海边 黄昏.jpg`。支持 PNG、JPG、JPEG、WebP。
- 立绘放 `assets/chars/<id>.png`，或按表情 `<id>_<表情>.png`（带表情的优先）。
- 立绘建议：透明底 PNG、竖图；背景建议 16:9。背景等比居中裁切，重要内容尽量放在中间。
- 没有素材直接跑：引擎画内置渐变背景和占位角色，别为了等图停工。

## 四、UI 条规

- 样式只进 `theme.toml`（在 creator.exe 的「样式」里保存），不要在剧本里写颜色字号。
- 一套主题只用一个主色 `accent`：名字文字、继续箭头、好感度飘字全吃它，别处别再发明新颜色。默认 UI 无边框、选项平板化，装饰留给创作者自己的美术。
- 改完先在「样式」里预览再保存；保存到根目录 `theme.toml` 生效。成套主题放 `themes/*.toml`，展开「本地主题」即可选择。
- 优先调整圆角、字号和透明度。画面太亮时可适当调高背景压暗。

## 五、发布条规

1. 在项目根目录运行 `.\creator.exe --check story.txt | Out-String`：ERROR（语法错）必须改到全过；WARN 逐条处理或确认是故意的。
2. 从头玩一遍，全部选项至少点一次，确认每条分支都汇合、没有穿帮的背景/角色。
3. 在 creator.exe 保存后导出，只发送导出文件夹。确认其中有游戏 EXE、game.pak、游戏说明、许可说明和 assets/music/。把新导出的整个目录压缩后再解压测试，避免把存档交给玩家。

## 六、一个游戏文件夹的标准长相

    MyGame/
      creator.exe               工作台（可从原项目目录启动）
      rust-galgame-engine.exe   试玩和导出程序，放在 creator.exe 旁边
      story.txt                 剧本（你主要改这个）
      routes/                   支线文件（可选）
      theme.toml                当前主题
      themes/                   主题库 .toml（可选）
      assets/bg/ assets/chars/  素材
      assets/music/             MP3 歌单
      assets/save1.txt          玩家存档（手动保存时生成，不随项目导出）
      save1.txt                 工作台试读存档

一键建骨架：在引擎文件夹运行 `.\creator.exe --new MyGame | Out-String`，再用 `.\creator.exe MyGame/story.txt` 打开，不需要复制 EXE。

## 七、引擎代码条规（改引擎的人看）

- `src/script.rs` 只管把文本变成步骤 + 条规提醒，不碰界面。
- `src/theme.rs` 只管 UI 数值、预设和 theme.toml 存读。
- `src/main.rs` 管播放和命令行。玩家操作在 `controls.rs`，创作面板在 `studio.rs`，打包在 `package.rs`。
- 新功能先问三句：创作者不用学新概念吗？不加依赖能做吗？--check 能顺手检查吗？能，才加。
- 改解析或体检规则必须加单测（`cargo test`），改完跑 `.\creator.exe --check story.txt | Out-String` 再交付。
