# 素材就放这里，往里丢图就能用，不用改代码

voice/  可选的台词配音。在剧本的台词上一行写 `voice 小雪01.mp3`，一条指令只管一句。工作台「剧本 → 逐句配音」中点「刷新配音」查看新录音。

bg/     所有背景图放在这一层。在 creator.exe 的「背景」刷新图片，点文件名预览，再保存到当前场景。
        支持 png / jpg / jpeg / webp。找不到图时引擎自动画内置渐变背景。

chars/  立绘：文件名 = 角色id.png，例如 assets/chars/yuki.png
        也支持按表情：assets/chars/yuki_happy.png（优先读带表情的）

没有素材也能直接开工：引擎会画内置渐变背景和占位角色。

触碰立绘也放在 chars/，例如 yuki_touch.png，特定表情可用 yuki_shy_touch.png 覆盖。
请和基础表情保持相同画布和人物位置。示例角色包含 normal、happy、shy、surprise、sad、touch 六张透明 PNG。

music/ 放 MP3，按 M 选歌。背景和立绘编辑请打开 creator.exe。
