use super::*;
use std::path::Path;

pub type Key = (String, String);
pub const FAV: &str = "好感度";

#[derive(Clone, Copy)]
pub struct Spec {
    pub initial: i32,
    pub min: i32,
    pub max: i32,
}

#[derive(Clone)]
enum Action {
    Change(i32, bool),
    Branch(String, i32, String),
}

#[derive(Clone)]
struct Rule {
    key: Key,
    action: Action,
    line: usize,
}

#[derive(Default)]
pub struct Config {
    pub source: String,
    specs: BTreeMap<Key, Spec>,
    rules: HashMap<String, Vec<Rule>>,
    pub bubbles: BTreeMap<Key, Vec<String>>,
}

pub fn path(entry: &Path) -> PathBuf {
    if entry.file_name().is_some_and(|s| s.eq_ignore_ascii_case("story.txt")) {
        entry.with_file_name("values.ini")
    } else {
        entry.with_extension("values.ini")
    }
}

pub fn read(entry: &Path) -> Result<String, String> {
    let file = path(entry);
    match std::fs::read_to_string(&file) {
        Ok(text) => Ok(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("{}：{e}", file.display())),
    }
}

pub fn compare(v: i32, op: &str, rhs: i32) -> bool {
    match op {
        "<" => v < rhs, "<=" => v <= rhs, ">" => v > rhs, ">=" => v >= rhs,
        "==" => v == rhs, "!=" => v != rhs, _ => false,
    }
}

impl Config {
    pub fn parse(source: String) -> Result<Self, String> {
        let mut cfg = Self::default();
        let mut id = "";
        for (index, raw) in source.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = index + 1;
            let fail = |msg: &str| format!("数值配置第{line}行：{msg}");
            let s = raw.trim();
            if s.is_empty() || s.starts_with('#') { continue; }
            if let Some(name) = s.strip_prefix('[').and_then(|v| v.strip_suffix(']')) {
                id = name.trim();
                if id.is_empty() || id.contains(char::is_whitespace) || id.contains(['[', ']']) {
                    return Err(fail("角色名应写成 [yuki]"));
                }
                continue;
            }
            if id.is_empty() { return Err(fail("请先写角色 ID，例如 [yuki]")); }
            if s.starts_with("at ") {
                let args: Vec<_> = s.split_whitespace().collect();
                let (label, name, action) = match args.as_slice() {
                    [_, label, name, token] if token.starts_with(['+', '-', '=']) => {
                        let amount = token.trim_start_matches('=');
                        if token.starts_with("==") { return Err(fail("赋值请用 =10")); }
                        let n = amount.parse().map_err(|_| fail("变化量应为 +5、-2 或 =10"))?;
                        (*label, *name, Action::Change(n, token.starts_with('=')))
                    }
                    [_, label, "if", name, op, rhs, "->", target]
                        if matches!(*op, "<" | "<=" | ">" | ">=" | "==" | "!=") => {
                        let n = rhs.parse().map_err(|_| fail("比较值应为整数"))?;
                        (*label, *name, Action::Branch(op.to_string(), n, target.to_string()))
                    }
                    _ => return Err(fail("用法 at park 好感度 +5 或 at ending if 好感度 >= 5 -> happy")),
                };
                let key = (id.to_owned(), name.to_owned());
                if !cfg.specs.contains_key(&key) { return Err(fail(&format!("请先在 [{id}] 定义 {name}"))); }
                cfg.rules.entry(label.into()).or_default().push(Rule { key, action, line });
                continue;
            }
            let (name, value) = s.split_once('=').ok_or_else(|| fail("用法 好感度 = 0 或 气泡 = 嗯？|你好呀"))?;
            let name = name.trim();
            if name.is_empty() || name.contains(char::is_whitespace) { return Err(fail("名称不能为空或包含空格")); }
            if name == "气泡" || name.starts_with("气泡.") {
                let expr = name.strip_prefix("气泡.").unwrap_or("*");
                let words: Vec<String> = value.split('|').map(str::trim).map(String::from).collect();
                if expr.is_empty() || words.iter().any(|w| w.is_empty() || w.chars().count() > 16) {
                    return Err(fail("请填表情名，每条气泡写 1 到 16 个字，用 | 分隔"));
                }
                if cfg.bubbles.insert((id.into(), expr.into()), words).is_some() {
                    return Err(fail("同一角色的同类气泡请写在一行"));
                }
            } else {
                let n = value.split(',').map(|s| s.trim().parse::<i32>()).collect::<Result<Vec<_>, _>>()
                    .map_err(|_| fail("数值应为整数，例如 20 或 20, 0, 100"))?;
                let (initial, min, max) = match n.as_slice() {
                    [v] => (*v, 0, 100),
                    [v, lo, hi] => (*v, *lo, *hi),
                    _ => return Err(fail("请写 初值 或 初值, 下限, 上限")),
                };
                if min >= max || !(min..=max).contains(&initial) { return Err(fail("请检查初值、下限和上限")); }
                if cfg.specs.insert((id.into(), name.into()), Spec { initial, min, max }).is_some() {
                    return Err(fail(&format!("{id} 的 {name} 重复定义")));
                }
            }
        }
        cfg.source = source;
        Ok(cfg)
    }

    pub fn check(&self, script: &script::Script, targets: &mut std::collections::HashSet<String>) -> Vec<String> {
        let mut warnings = Vec::new();
        for (label, rules) in &self.rules {
            targets.insert(label.clone());
            for rule in rules {
                let mut check = |name: &str| {
                    if !script.labels.contains_key(name) {
                        warnings.push(format!("数值配置第{}行：找不到标签 {name}", rule.line));
                    }
                };
                check(label);
                if let Action::Branch(_, _, target) = &rule.action {
                    targets.insert(target.clone());
                    check(target);
                }
            }
        }
        warnings.sort();
        warnings
    }

    pub fn initial(&self) -> BTreeMap<Key, i32> {
        self.specs.iter().map(|(key, spec)| (key.clone(), spec.initial)).collect()
    }

    pub fn spec(&self, key: &Key) -> Spec {
        self.specs.get(key).copied().unwrap_or(Spec { initial: 0, min: 0, max: 100 })
    }

    pub fn accepts(&self, key: &Key) -> bool {
        key.1 == FAV || self.specs.contains_key(key)
    }
}

impl App {
    pub(super) fn run_rules(&mut self, label: &str, now: f64) -> Option<usize> {
        let rules = self.script.config.rules.get(label)?.clone();
        for rule in rules {
            match rule.action {
                Action::Change(amount, set) => self.change_value(rule.key, amount, set, now),
                Action::Branch(op, rhs, target) => {
                    if compare(self.values[&rule.key], &op, rhs) {
                        if let Some(&idx) = self.script.labels.get(&target) { return Some(idx); }
                    }
                }
            }
        }
        None
    }

    pub(super) fn change_value(&mut self, key: Key, amount: i32, set: bool, now: f64) {
        let spec = self.script.config.spec(&key);
        let old = *self.values.get(&key).unwrap_or(&spec.initial);
        let new = if set { amount } else { old.saturating_add(amount) }.clamp(spec.min, spec.max);
        self.values.insert(key.clone(), new);
        if old == new { return; }
        let name = self.script.speaker(&key.0, self.theme.accent).0;
        let msg = format!("{name} · {} {:+}", key.1, new as i64 - old as i64);
        self.backlog.push((String::new(), format!("{msg}（现在 {new}）")));
        if !self.skip {
            if self.changes.0 != now { self.changes = (now, Vec::new()); }
            if self.changes.1.len() < 3 { self.changes.1.push(msg); }
        }
    }
}

pub struct Editor {
    saved: String,
    text: String,
    error: String,
}

impl Editor {
    pub fn dirty(&self) -> bool { self.text != self.saved }

    fn save(&mut self, entry: &Path) -> Result<(), String> {
        Config::parse(self.text.clone())?;
        if read(entry)? != self.saved {
            return Err("磁盘上的数值已修改，请先复制当前内容，再重新打开项目。".into());
        }
        std::fs::write(path(entry), &self.text).map_err(|e| e.to_string())?;
        self.saved.clone_from(&self.text);
        Ok(())
    }
}

impl App {
    fn value_rows(&self, ui: &mut egui::Ui) {
        let mut last = "";
        for (key, &value) in &self.values {
            if last != key.0 {
                let (name, color) = self.script.speaker(&key.0, self.theme.accent);
                ui.label(RichText::new(name).color(color).strong().size(17.));
                last = &key.0;
            }
            let spec = self.script.config.spec(key);
            let progress = (value as f64 - spec.min as f64) / (spec.max as f64 - spec.min as f64);
            ui.horizontal(|ui| {
                ui.label(&key.1);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("{value} / {}", spec.max));
                });
            });
            ui.add(egui::ProgressBar::new(progress as f32).fill(self.theme.accent).desired_height(5.));
        }
    }

    pub(super) fn values_window(&mut self, ctx: &egui::Context) {
        if !self.show_values { return; }
        let mut open = true;
        egui::Window::new("角色数值").open(&mut open).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width(286.);
                egui::ScrollArea::vertical().max_height(ctx.screen_rect().height() * 0.6)
                    .show(ui, |ui| self.value_rows(ui));
            });
        self.show_values = open;
    }

    pub(super) fn values_tab(&mut self, ui: &mut egui::Ui, now: f64) {
        if self.value_editor.is_none() {
            match read(&self.story_path) {
                Ok(text) => self.value_editor = Some(Editor { saved: text.clone(), text, error: String::new() }),
                Err(e) => { ui.label(e); return; }
            }
        }
        let filename = path(&self.story_path);
        ui.label(filename.file_name().unwrap_or_default().to_string_lossy().as_ref());
        ui.collapsing("写法示例", |ui| {
            ui.monospace("[yuki]\n好感度 = 0\nat park 好感度 +5\n气泡 = 嗯？|好呀！\n气泡.shy = 有点害羞…");
            ui.label("把 park 换成剧本里的标签。每次进入该段时加分。");
        });
        let Some(editor) = &mut self.value_editor else { return };
        egui::ScrollArea::vertical().id_salt("values_text").max_height(240.).show(ui, |ui| {
            ui.add(egui::TextEdit::multiline(&mut editor.text).font(egui::TextStyle::Monospace)
                .desired_rows(9).desired_width(f32::INFINITY));
        });
        let mut reload = false;
        ui.horizontal_wrapped(|ui| {
            if ui.button("保存数值并预览").clicked() {
                match editor.save(&self.story_path) {
                    Ok(()) => { editor.error.clear(); reload = true; }
                    Err(e) => editor.error = e,
                }
            }
            if ui.add_enabled(!editor.dirty(), egui::Button::new("从磁盘重载")).clicked() {
                reload = true;
            }
        });
        if !editor.error.is_empty() { ui.colored_label(Color32::LIGHT_RED, &editor.error); }
        if reload {
            self.value_editor = None;
            self.reload_script_from_text(now);
        }
        if !self.script_error.is_empty() { ui.colored_label(Color32::LIGHT_RED, &self.script_error); }
        for w in self.script_warnings.iter().filter(|w| w.starts_with("数值配置")) {
            ui.colored_label(Color32::LIGHT_YELLOW, w);
        }
        ui.label("保存后从头预览。玩家按 V 查看数值。");
        self.value_rows(ui);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invalid_config_reports_line_and_missing_labels_block_export() {
        for line in ["心情 = 99,0,20", "心情 = 1,3", "at park 心情 +5", "气泡 = 哈哈|", "气泡. = 嘿"] {
            let err = Config::parse(format!("[yuki]\n{line}")).err().unwrap();
            assert!(err.contains("第2行"));
        }
        let dir = PathBuf::from(format!("target/values-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let entry = dir.join("story.txt");
        std::fs::write(&entry, "label start:\n早上好").unwrap();
        let mut editor = Editor { saved: String::new(), text: "[yuki]\n心情 = 1".into(), error: String::new() };
        editor.save(&entry).unwrap();
        let disk = "[yuki]\n心情 = 1\nat start if 心情 >= 1 -> missing";
        std::fs::write(path(&entry), disk).unwrap();
        editor.text.push('2');
        assert!(editor.save(&entry).is_err());
        assert_eq!(read(&entry).unwrap(), disk);
        let out = dir.join("out");
        let err = package::export(&entry, &dir, &out, Path::new("Cargo.toml")).unwrap_err();
        assert!(err.to_string().contains("missing") && !out.exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn tutorial_snippets_unlock_the_second_ending() {
        let src = include_str!("../docs/剧本教程.md").split("```txt").nth(1).unwrap().split("```").next().unwrap();
        let config = include_str!("../docs/数值教程.md").split("```ini").nth(1).unwrap().split("```").next().unwrap();
        let mut script = script::parse_script(src).unwrap();
        script.config = Config::parse(config.into()).unwrap();
        assert!(script.lint().is_empty(), "{:?}", script.lint());
        let mut app = App::from_script("story.txt".into(), "theme.toml".into(), Theme::default(), src.into(), String::new(), script);
        for route in ["give", "keep"] {
            app.restart(0.);
            for _ in 0..2 {
                app.revealed = f32::MAX;
                app.advance(1.);
            }
            assert!(app.current_choice().is_some());
            app.choose(route, 2.);
            app.revealed = f32::MAX;
            app.advance(3.);
            assert_eq!(app.current_text().unwrap().1.contains("明天"), route == "give");
            assert_eq!(app.values[&("yuki".into(), "傲娇值".into())], if route == "give" {17} else {20});
        }
    }

    #[test]
    fn example_endings() {
        let entry = PathBuf::from("examples/full_example.txt");
        let src = include_str!("../examples/full_example.txt");
        for (route, yuki, alice, mood) in [("help_yuki",7,1,17), ("buy_tea",0,4,20), ("go_home",0,0,20)] {
            let script = script::parse_project(&entry, src).unwrap();
            let mut app = App::from_script(entry.clone(), "theme.toml".into(), Theme::default(), src.into(), String::new(), script);
            app.restart(0.);
            for _ in 0..30 {
                if app.current_choice().is_some() { app.choose(route, 1.); }
                if app.is_end() { break; }
                app.revealed = f32::MAX;
                app.advance(2.);
            }
            assert!(app.is_end() && app.script_error.is_empty());
            assert_eq!(app.values[&("yuki".into(), FAV.into())], yuki);
            assert_eq!(app.values[&("alice".into(), FAV.into())], alice);
            assert_eq!(app.values[&("yuki".into(), "傲娇值".into())], mood);
            assert_eq!(app.backlog.iter().any(|(_,t)| t.contains("我等你")), yuki == 7);
        }
    }

    #[test]
    fn save_restore_bounds_and_legacy() {
        let dir = PathBuf::from(format!("target/values-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let src = "label start:\nfav yuki +2\n你好\nlabel finish:\n再见";
        let mut script = script::parse_script(src).unwrap();
        script.config = Config::parse("[yuki]\n心情 = 0,-10,10\nat start 心情 +4\nat finish 心情 =-12".into()).unwrap();
        let mut app = App::from_script(dir.join("story.txt"), "theme.toml".into(), Theme::default(), src.into(), String::new(), script);
        app.restart(0.);
        app.save_game();
        app.revealed = f32::MAX;
        app.advance(1.);
        let key = ("yuki".into(), "心情".into());
        assert_eq!(app.values[&key], -10);
        for i in 2..6 {
            app.load_game(i as f64);
            assert_eq!(app.values[&key], 4);
            assert_eq!(app.values[&("yuki".into(), FAV.into())], 2);
        }
        std::fs::write(dir.join("save1.txt"), format!("idx={}\nfav yuki 8\n", app.idx)).unwrap();
        app.load_game(6.);
        assert_eq!(app.values[&key], 0);
        assert_eq!(app.values[&("yuki".into(), FAV.into())], 8);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
