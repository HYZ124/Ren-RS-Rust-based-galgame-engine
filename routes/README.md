# 剧情支线

先改 `weekend.txt` 里的台词。保存后在 creator.exe 的「剧本」里点「重载并预览」。

新建 `rain.txt` 时，在主剧本 `story.txt` 末尾的 `end` 后加一行 `include routes/rain.txt`。只在主剧本写 include。

```text
label rain:
    Yuki: 雨停了！
    return
```

在主线想插入这段的地方写 `call rain`，播完会接着往下走。要直接转到另一条线就用 `jump`。每个标签名只能用一次。
