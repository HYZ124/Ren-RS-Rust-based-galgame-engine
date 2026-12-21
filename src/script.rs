//! 剧本解析器：整个引擎最“简单粗暴”的部分。
//!
//! 格式（每行一命令，空行和 # 开头忽略）见 story.txt 和 README.md。
//! 这里故意不用语法树、不用表达式，就是一个线性步骤列表，
//! 顺序执行，choice 就地停住，jump 跳到 label。够用，且快。

use std::collections::HashMap;

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Background(String),
    ShowChar { id: String, expr: String, pos: String },
    HideChar(String),
    Say { speaker: String, text: String },
    Narrate(String),
    /// (选项文字, 目标 label)
    Choice(Vec<(String, String)>),
    Jump(String),
    Call(String),
    Return,
    End,
    Face { id: String, expr: String },
    Label(String),
    /// 好感度：is_set=true 时 amount 是设为的值，否则是增量（可负），运行时夹在 0~100
    Fav { id: String, amount: i32, is_set: bool },
    /// 条件跳转：好感度满足 op value 时跳 target，否则往下走。例：if yuki >= 30 -> good_end
    IfFav { id: String, op: String, value: i32, target: String },
}

pub struct Script {
    pub steps: Vec<Step>,
    pub labels: HashMap<String, usize>,
    /// 每步对应的源码行号（1 起），报错和条规提醒用，创作者不用数步数
    pub step_lines: Vec<usize>,
    sources: Vec<(String, usize)>,
}

impl Script {
    pub fn location(&self, line: usize) -> String {
        match self.sources.get(line.saturating_sub(1)) {
            Some((file, n)) => format!("{} 第{}行", file, n),
            None => format!("第{}行", line),
        }
    }

    /// 仅替换实际执行过的那条 bg，保留其余文本、缩进和换行符。
    pub fn save_background(&mut self, entry: &std::path::Path, editor: &mut String,
                           step: usize, name: &str) -> Result<(), String> {
        let changed = "剧本已变动，请先保存修改并重新载入剧本";
        let line = *self.step_lines.get(step).ok_or(changed)?;
        let (file, n) = self.sources.get(line - 1).ok_or(changed)?;
        let Some(Step::Background(old)) = self.steps.get(step) else { return Err(changed.into()) };
        let path = entry.with_file_name(file);
        let mut text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        if path == entry && &text != editor { return Err(changed.into()); }
        let current = parse_project(entry, editor)?;
        if current.steps != self.steps || current.sources != self.sources {
            return Err(changed.into());
        }
        let mut rows = text.split_inclusive('\n');
        let offset: usize = rows.by_ref().take(n - 1).map(str::len).sum();
        let row = rows.next().ok_or(changed)?;
        let cmd = row.trim();
        if cmd.strip_prefix("bg ").map(|s| s.trim().trim_matches('"')) != Some(old.as_str()) {
            return Err(changed.into());
        }
        let start = offset + row.len() - row.trim_start().len();
        text.replace_range(start..start + cmd.len(), &format!("bg {}", name));
        std::fs::write(&path, &text).map_err(|e| e.to_string())?;
        if path == entry { *editor = text; }
        self.steps[step] = Step::Background(name.to_owned());
        Ok(())
    }

    /// 条规检查（docs/RULES.md）：语法能跑通不算完，顺手把常见写错提醒出来。
    /// 只提醒不拦截；每条带行号，按行号排序。
    pub fn lint(&self) -> Vec<String> {
        use std::collections::{HashMap, HashSet};
        let mut out: Vec<(usize, String)> = Vec::new();
        let line_of = |i: usize| self.step_lines.get(i).copied().unwrap_or(i + 1);

        // 被 jump / choice / if 指向过的 label
        let mut targeted: HashSet<&str> = HashSet::new();
        for s in &self.steps {
            match s {
                Step::Jump(t) | Step::Call(t) => { targeted.insert(t.as_str()); }
                Step::Choice(opts) => { for (_, t) in opts { targeted.insert(t.as_str()); } }
                Step::IfFav { target, .. } => { targeted.insert(target.as_str()); }
                _ => {}
            }
        }
        // 说过话的角色（小写归一：Yuki 认作 yuki）
        let mut speakers: HashSet<String> = HashSet::new();
        for s in &self.steps {
            if let Step::Say { speaker, .. } = s {
                speakers.insert(speaker.to_lowercase());
            }
        }
        let mut shown: HashSet<String> = HashSet::new();
        let mut first_show: HashMap<String, usize> = HashMap::new();
        for (i, s) in self.steps.iter().enumerate() {
            if let Step::ShowChar { id, .. } = s {
                shown.insert(id.to_lowercase());
                first_show.entry(id.to_lowercase()).or_insert(line_of(i));
            }
        }

        let mut blocked = false; // 在 jump/choice/call/if 之后、下一个 label 之前
        let mut blocked_warned = false;
        for (i, s) in self.steps.iter().enumerate() {
            let ln = line_of(i);
            match s {
                Step::Label(name) => {
                    blocked = false;
                    blocked_warned = false;
                    if i > 0 && !targeted.contains(name.as_str()) {
                        out.push((ln, format!(
                            "label {} 没被任何 jump/choice 指向（写错名字？或这段已经没用了）", name)));
                    }
                    if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                        out.push((ln, format!(
                            "label 建议小写蛇形命名（a-z0-9_），如 {} -> {}", name, name.to_lowercase().replace('-', "_"))));
                    }
                }
                Step::Call(_) | Step::Face { .. } => {}
                Step::Jump(_) | Step::Return | Step::End => { blocked = true; blocked_warned = false; }
                Step::Choice(opts) => {
                    if opts.len() < 2 {
                        out.push((ln, "choice 只有一个选项，要么补一个，要么直接写台词/Narrate".into()));
                    }
                    blocked = true;
                    blocked_warned = false;
                }
                Step::Background(_) => {
                    if blocked && !blocked_warned {
                        out.push((ln, "这步在跳转或结束之后到不了（缺 label 或多写了内容）".into()));
                        blocked_warned = true;
                    }
                }
                Step::ShowChar { id, .. } => {
                    if !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                        out.push((ln, format!(
                            "角色 id {} 建议全小写（a-z0-9_），立绘文件 chars/{}.png 才好对上", id, id.to_lowercase())));
                    }
                    if blocked && !blocked_warned {
                        out.push((ln, "这步在跳转或结束之后到不了（缺 label 或多写了内容）".into()));
                        blocked_warned = true;
                    }
                }
                Step::HideChar(id) => {
                    if !shown.contains(&id.to_lowercase()) {
                        out.push((ln, format!("hide 了从没上场过的角色 {}", id)));
                    }
                }
                Step::Fav { id, .. } => {
                    if !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                        out.push((ln, format!("好感度 id {} 建议全小写（a-z0-9_），要和 char 的 id 对上", id)));
                    }
                    if blocked && !blocked_warned {
                        out.push((ln, "这步在跳转或结束之后到不了（缺 label 或多写了内容）".into()));
                        blocked_warned = true;
                    }
                }
                Step::IfFav { id, value, .. } => {
                    if !id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_') {
                        out.push((ln, format!("好感度 id {} 建议全小写（a-z0-9_），要和 char 的 id 对上", id)));
                    }
                    if *value < 0 || *value > 100 {
                        out.push((ln, format!("好感度阈值 {} 超出 0~100，建议改回这个区间内", value)));
                    }
                }
                Step::Say { text, .. } | Step::Narrate(text) => {
                    if text.chars().count() > 120 {
                        out.push((ln, "这句超过 120 字，对话框要翻很久，建议拆成两行".into()));
                    }
                    if blocked && !blocked_warned {
                        out.push((ln, "这步在跳转或结束之后到不了（缺 label 或多写了内容）".into()));
                        blocked_warned = true;
                    }
                }
            }
        }
        // 上场却从没说过话的角色（只在第一次上场那行提醒一次）
        for (id, ln) in &first_show {
            if !speakers.contains(id) {
                out.push((*ln, format!("角色 {} 上场了但从没说过话（哑巴角色？或忘了写台词）", id)));
            }
        }
        out.sort_by_key(|(ln, _)| *ln);
        out.into_iter().map(|(ln, m)| format!("{}：{}", self.location(ln), m)).collect()
    }
}

/// 入口文件按顺序展开支线，保留文件名和原始行号供编辑器定位。
pub fn parse_project(path: &std::path::Path, text: &str) -> Result<Script, String> {
    parse_expanded(path, text).map(|(script, _)| script)
}

pub fn parse_expanded(path: &std::path::Path, text: &str) -> Result<(Script, String), String> {
    let mut expanded = String::new();
    let mut sources = Vec::new();
    let root = path.parent().unwrap_or(std::path::Path::new("."));
    let entry = path.file_name().unwrap_or_default().to_string_lossy();
    for (i, line) in text.lines().enumerate() {
        if let Some(name) = line.trim().strip_prefix("include ") {
            let name = name.trim().trim_matches('"');
            let file = std::path::Path::new(name);
            if name.is_empty() || !file.components().all(|c| matches!(c, std::path::Component::Normal(_))) {
                return Err(format!("第{}行：include 请使用项目内的相对路径", i + 1));
            }
            let data = std::fs::read_to_string(root.join(file))
                .map_err(|e| format!("第{}行：读取 {} 失败：{}", i + 1, name, e))?;
            for (j, sub) in data.lines().enumerate() {
                if sub.trim().starts_with("include ") {
                    return Err(format!("{} 第{}行：只允许入口剧本使用 include", name, j + 1));
                }
                sources.push((name.to_owned(), j + 1));
                expanded.push_str(sub);
                expanded.push('\n');
            }
        } else {
            sources.push((entry.to_string(), i + 1));
            expanded.push_str(line);
            expanded.push('\n');
        }
    }
    let mut script = parse_script(&expanded).map_err(|e| {
        if let Some((num, msg)) = e.strip_prefix('第').and_then(|v| v.split_once("行：")) {
            if let Some((file, n)) = num.parse::<usize>().ok().and_then(|k| sources.get(k.checked_sub(1)?)) {
                return format!("{} 第{}行：{}", file, n, msg);
            }
        }
        e
    })?;
    script.sources = sources;
    Ok((script, expanded))
}

pub fn parse_script(text: &str) -> Result<Script, String> {
    let mut steps: Vec<Step> = Vec::new();
    let mut step_lines: Vec<usize> = Vec::new();
    let mut labels: HashMap<String, usize> = HashMap::new();
    let lines: Vec<&str> = text.lines().collect();
    let mut i = 0usize;

    while i < lines.len() {
        let lineno = i + 1;
        let line = lines[i].trim();
        i += 1;
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }

        // label 名:
        if let Some(name) = line.strip_suffix(':') {
            let name = name.trim();
            if name.starts_with("label ") {
                let name = name["label ".len()..].trim();
                if name.is_empty() { return Err(format!("第{}行：label 缺少名字", lineno)); }
                if labels.contains_key(name) {
                    return Err(format!("第{}行：label 重复：{}", lineno, name));
                }
                labels.insert(name.to_string(), steps.len());
                step_lines.push(lineno);
                steps.push(Step::Label(name.to_string()));
                continue;
            }
        }

        // menu 的每项只做一次跳转，复用 choice 的运行逻辑。
        if line == "menu:" {
            let mut options = Vec::new();
            let indent = lines[i - 1].len() - lines[i - 1].trim_start().len();
            let bad = |n| format!("第{}行：menu 下缩进写 \"选项\":，下一行再缩进写 jump 标签", n);
            while i < lines.len() {
                let item = lines[i].trim();
                if item.is_empty() || item.starts_with('#') || item.starts_with("//") {
                    i += 1;
                    continue;
                }
                let depth = lines[i].len() - lines[i].trim_start().len();
                if depth <= indent { break; }
                let title = item.strip_suffix(':').map(str::trim)
                    .and_then(|v| v.strip_prefix('"')).and_then(|v| v.strip_suffix('"'))
                    .filter(|v| !v.trim().is_empty()).ok_or_else(|| bad(i + 1))?;
                i += 1;
                let next = lines.get(i).ok_or_else(|| bad(i))?;
                if next.len() - next.trim_start().len() <= depth { return Err(bad(i + 1)); }
                let dest = next.trim().strip_prefix("jump ").map(str::trim)
                    .filter(|v| !v.is_empty()).ok_or_else(|| bad(i + 1))?;
                options.push((title.to_owned(), dest.to_owned()));
                i += 1;
            }
            if options.is_empty() { return Err(bad(lineno)); }
            step_lines.push(lineno);
            steps.push(Step::Choice(options));
            continue;
        }

        // choice:  后面跟若干行 "  - 文字 -> label"
        if line == "choice:" {
            let mut options = Vec::new();
            while i < lines.len() {
                let opt_line = lines[i].trim();
                if !opt_line.starts_with('-') {
                    break;
                }
                let opt_lineno = i + 1;
                i += 1;
                let body = opt_line[1..].trim();
                let Some((txt, target)) = body.split_once("->") else {
                    return Err(format!(
                        "第{}行：选项格式应为 - 文字 -> label名",
                        opt_lineno
                    ));
                };
                options.push((txt.trim().to_string(), target.trim().to_string()));
            }
            if options.is_empty() {
                return Err(format!("第{}行：choice 下面没有选项", lineno));
            }
            step_lines.push(lineno);
            steps.push(Step::Choice(options));
            continue;
        }

        let mut parts = line.splitn(2, ' ');
        let cmd = parts.next().unwrap_or("");
        let rest = parts.next().unwrap_or("").trim();

        match cmd {
            "face" => {
                let args: Vec<_> = rest.split_whitespace().collect();
                let [id, expr] = args.as_slice() else {
                    return Err(format!("第{}行：用法 face 角色id 表情", lineno));
                };
                step_lines.push(lineno);
                steps.push(Step::Face { id: id.to_string(), expr: expr.to_string() });
            }
            "call" if !rest.is_empty() => {
                step_lines.push(lineno);
                steps.push(Step::Call(rest.into()));
            }
            "return" | "end" if rest.is_empty() => {
                step_lines.push(lineno);
                steps.push(if cmd == "return" { Step::Return } else { Step::End });
            }
            "call" | "return" | "end" => return Err(format!("第{}行：用法 call 标签、return 或 end", lineno)),
            "bg" if !rest.is_empty() => { step_lines.push(lineno); steps.push(Step::Background(rest.trim_matches('"').into())); }
            "char" => {
                let mut it = rest.split_whitespace();
                let id = it.next().unwrap_or("???").to_string();
                let expr = it.next().unwrap_or("normal").to_string();
                let pos = it.next().unwrap_or("center").to_string();
                step_lines.push(lineno);
                steps.push(Step::ShowChar { id, expr, pos });
            }
            "hide" => { step_lines.push(lineno); steps.push(Step::HideChar(rest.to_string())); }
            "jump" => { step_lines.push(lineno); steps.push(Step::Jump(rest.trim_matches('"').into())); }
            "narrate" => { step_lines.push(lineno); steps.push(Step::Narrate(rest.to_string())); }
            // fav yuki +5（加）/ fav yuki -3（减）/ fav yuki =20 或 fav yuki 20（设为）
            "fav" => {
                let bad = || format!("第{}行：fav 格式应为 fav 角色id +数值（加）或 fav 角色id 数值（设为）", lineno);
                let mut it = rest.split_whitespace();
                let Some(id) = it.next() else { return Err(bad()) };
                let Some(token) = it.next() else { return Err(bad()) };
                let (amount, is_set) = if let Some(v) = token.strip_prefix('=') {
                    let v = if v.is_empty() { it.next().unwrap_or("") } else { v };
                    (v.parse::<i32>().map_err(|_| bad())?, true)
                } else if token.starts_with('+') || token.starts_with('-') {
                    (token.parse::<i32>().map_err(|_| bad())?, false)
                } else {
                    (token.parse::<i32>().map_err(|_| bad())?, true)
                };
                step_lines.push(lineno);
                steps.push(Step::Fav { id: id.to_string(), amount, is_set });
            }
            // if yuki >= 30 -> good_end（满足才跳，不满足往下走）
            "if" => {
                let bad = || format!("第{}行：if 格式应为 if 角色id >= 数值 -> label名", lineno);
                let Some((cond, target)) = rest.split_once("->") else { return Err(bad()) };
                let ct: Vec<&str> = cond.split_whitespace().collect();
                if ct.len() != 3 { return Err(bad()) }
                if !["<", "<=", ">", ">=", "==", "!="].contains(&ct[1]) { return Err(bad()) }
                let value: i32 = ct[2].parse().map_err(|_| bad())?;
                let target = target.trim();
                if target.is_empty() { return Err(bad()) }
                step_lines.push(lineno);
                steps.push(Step::IfFav { id: ct[0].to_string(), op: ct[1].to_string(), value, target: target.to_string() });
            }
            // ---- 下面是正文：要么 "名字: 台词"，要么整行旁白 ----
            _ => {
                step_lines.push(lineno);
                if let Some((speaker, text)) = split_say(line) {
                    steps.push(Step::Say { speaker, text });
                } else {
                    steps.push(Step::Narrate(line.to_string()));
                }
            }
        }
    }

    // jump / choice 目标检查：尽早报错，创作者不用对着黑屏猜（报源码行号）
    for (n, s) in steps.iter().enumerate() {
        let ln = step_lines.get(n).copied().unwrap_or(n + 1);
        match s {
            Step::Call(t) if !labels.contains_key(t) => {
                return Err(format!("第{}行：call 目标不存在：{}", ln, t));
            }
            Step::Jump(t) if !labels.contains_key(t) => {
                return Err(format!("第{}行：jump 目标不存在：{}", ln, t));
            }
            Step::Choice(opts) => {
                for (_, t) in opts {
                    if !labels.contains_key(t) {
                        return Err(format!("第{}行：选项跳到不存在的 label：{}", ln, t));
                    }
                }
            }
            Step::IfFav { target, .. } if !labels.contains_key(target) => {
                return Err(format!("第{}行：if 跳到不存在的 label：{}", ln, target));
            }
            _ => {}
        }
    }

    Ok(Script { steps, labels, step_lines, sources: Vec::new() })
}

/// "Yuki: 你好" / "Yuki：你好" → (名字, 台词)。
/// 规则粗暴：冒号前必须没有空格且不超过 24 字，避免把句子里的冒号误判。
fn split_say(line: &str) -> Option<(String, String)> {
    for sep in [": ", "：", ":"] {
        if let Some((who, what)) = line.split_once(sep) {
            let who = who.trim();
            let what = what.trim();
            if !who.is_empty()
                && who.len() <= 24
                && !who.contains(' ')
                && !who.contains('　')
                && !what.is_empty()
            {
                return Some((who.to_string(), what.to_string()));
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_all_commands() {
        let src = "\
# 注释\n\
bg sunset\n\
char yuki happy left\n\
Yuki: 你好呀！\n\
这是一行旁白。\n\
choice:\n\
  - 去图书馆 -> lib\n\
  - 回教室 -> room\n\
label lib:\n\
Yuki: 走吧。\n\
jump room\n\
label room:\n\
hide yuki\n";
        let s = parse_script(src).unwrap();
        assert_eq!(s.labels["lib"], 5);
        assert!(matches!(s.steps[0], Step::Background(ref b) if b == "sunset"));
        assert!(matches!(s.steps[2], Step::Say { .. }));
        assert!(matches!(s.steps[3], Step::Narrate(_)));
        assert!(matches!(s.steps[4], Step::Choice(ref o) if o.len() == 2));
    }

    #[test]
    fn bad_jump_errors() {
        assert!(parse_script("jump nowhere\n").is_err());
    }

    #[test]
    fn chinese_colon_say() {
        let s = parse_script("小雪：你好\n").unwrap();
        assert!(matches!(&s.steps[0], Step::Say { speaker, .. } if speaker == "小雪"));
    }

    #[test]
    fn lint_clean_script_is_quiet() {
        let s = parse_script("bg sunset\nchar yuki happy left\nYuki: 你好\njump end\nlabel end:\nYuki: 再见\n").unwrap();
        assert!(s.lint().is_empty(), "{:?}", s.lint());
    }

    #[test]
    fn lint_catches_unreachable_and_unused() {
        let s = parse_script(
            "bg sunset\njump end\nYuki: 到不了我\nlabel end:\nYuki: 终点\nlabel orphan:\nYuki: 没人指我\n",
        ).unwrap();
        let w = s.lint();
        assert!(w.iter().any(|m| m.contains("到不了")), "{:?}", w);
        assert!(w.iter().any(|m| m.contains("orphan")), "{:?}", w);
    }

    #[test]
    fn lint_catches_silent_char_and_bad_jump_line() {
        let s = parse_script("char bob normal center\n旁白一句\n").unwrap();
        assert!(s.lint().iter().any(|m| m.contains("bob")), "{:?}", s.lint());
        let e = parse_script("#c\n\njump nowhere\n").err().unwrap();
        assert!(e.contains("第3行"), "{}", e);
    }

    #[test]
    fn parse_fav_and_if() {
        let s = parse_script(
            "fav yuki +5\nfav alice -2\nfav bob = 40\nfav carol 30\nif yuki >= 3 -> good_end\nlabel good_end:\nYuki: 好耶\n",
        ).unwrap();
        assert!(matches!(&s.steps[0], Step::Fav { amount: 5, is_set: false, .. }));
        assert!(matches!(&s.steps[1], Step::Fav { amount: -2, is_set: false, .. }));
        assert!(matches!(&s.steps[2], Step::Fav { amount: 40, is_set: true, .. }));
        assert!(matches!(&s.steps[3], Step::Fav { amount: 30, is_set: true, .. }));
        assert!(matches!(&s.steps[4], Step::IfFav { ref op, value: 3, .. } if op == ">="));
        // label 只被 if 指到时不该被 lint 当死代码
        assert!(!s.lint().iter().any(|m| m.contains("good_end 没被")), "{:?}", s.lint());
        assert!(parse_script("fav yuki\n").is_err());
        assert!(parse_script("if yuki >> 3 -> x\nlabel x:\n").is_err());
        assert!(parse_script("if yuki >= 3 -> ghost\n").is_err());
    }
}
