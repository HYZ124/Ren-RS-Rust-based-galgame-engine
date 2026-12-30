# 完整示例

在项目根目录运行 `.\creator.exe examples/shake.txt`，按 F1 收起工作台，按空格看惊恐急抖、走位时轻颤和镜像人物脸红。鼠标从小雪移到爱丽丝身上，可以分别触发她们的短句。修改台词气泡请打开 [shake.values.ini](shake.values.ini)。[动作教程](../docs/剧本教程.md)

运行 `.\rust-galgame-engine.exe examples/characters.txt` 试玩角色走位、镜像和触碰。按 1 或 2 选择书签的去向。用 `.\creator.exe examples/characters.txt` 打开工作台查看指令。

在项目根目录的 PowerShell 里运行 `.\rust-galgame-engine.exe examples/full_example.txt`，可以试玩好感度分支，不会覆盖主剧本。
打开同名的 `.values.ini` 看选择怎样加分、决定结局和触发气泡。复制示例时，请将两个文件分别命名为 `story.txt` 和 `values.ini`。[数值教程](../docs/数值教程.md)
