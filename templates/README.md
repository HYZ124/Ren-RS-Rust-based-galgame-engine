# 空白剧本

新项目默认只有「开始」。在工作台「主页」选择标题和背景，保存到 `home.ini`。想加番外时，可将自定义按钮指向剧本标签。

`story.txt` 是双分支模板。在项目根目录的 PowerShell 里运行 `.\creator.exe --new MyGame | Out-String`，再运行 `.\creator.exe MyGame/story.txt`。

写剧情改 `story.txt`。调整角色数值、标签规则和气泡改 `values.ini`。改了剧情标签，也要同步修改对应的 `at` 规则。[数值教程](../docs/数值教程.md)
