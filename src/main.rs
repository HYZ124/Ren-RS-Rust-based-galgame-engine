mod package;
mod music;
mod background;
const CREATOR: bool = cfg!(feature = "creator");
const TITLE: &str = if CREATOR { "创作者工作台" } else { "放学后的约定" };
mod script;
mod theme;

use eframe::egui;
use egui::{
    Align2, Area, Color32, Rounding, FontData, FontDefinitions, FontFamily, FontId, Id,
    Pos2, Rect, RichText, TextureHandle, Vec2,
};
use script::{Step};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use theme::Theme;

const DEMO_SCRIPT: &str = "bg sunset\n这是一个后备示例：把 story.txt 放在程序同目录即可。\n";

#[derive(Clone)]
struct CharState {
    expr: String,
    pos: String,
    entered_at: f64,
}

struct App {
    script_text: String,
    saved_entry: Option<String>,
    script_error: String,
    script_warnings: Vec<String>,
    script: script::Script,
    theme: Theme,
    // 运行时状态
    idx: usize,
    returns: Vec<usize>,
    entered_idx: Option<usize>,
    bg_editor: background::Editor,
    background: String,
    prev_background: String,
    bg_changed_at: f64,
    chars: BTreeMap<String, CharState>,
    favs: HashMap<String, i32>,
    fav_popup: Option<(String, i32, f64)>,
    backlog: Vec<(String, String)>,
    revealed: f32,
    last_time: f64,
    auto: bool,
    auto_timer: f32,
    skip: bool,
    package: Option<package::Package>,
    music: music::Music,
    show_editor: bool,
    show_backlog: bool,
    status: String,
    masks: HashMap<String, Vec<bool>>,
    textures: HashMap<String, Option<(TextureHandle, [usize; 2])>>,
    story_path: PathBuf,
    theme_path: PathBuf,
}

impl App {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(PathBuf::from));
        if !CREATOR {
            if let Some(dir) = exe_dir.filter(|p| p.join("game.pak").exists()) {
                let mut package = package::Package::open(&dir.join("game.pak"));
                let text = package.as_mut().and_then(|pak| pak.text("story.txt")).unwrap_or_default();
                let theme = package.as_mut().and_then(|pak| pak.text("theme.toml"))
                    .map(|s| Theme::from_text(&s)).unwrap_or_default();
                let script = script::parse_script(&text).ok().filter(|s| !s.steps.is_empty())
                    .unwrap_or_else(|| script::parse_script("游戏资源加载失败。").unwrap());
                let mut app = Self::from_script(dir.join("story.txt"), dir.join("theme.toml"), theme, text, String::new(), script);
                app.package = package;
                return app;
            }
        }
        let arg = std::env::args().nth(1);
        // 双击或快捷方式启动时，工作目录可能和游戏目录不同。
        let root = std::env::current_exe().ok()
            .and_then(|exe| exe.parent().map(PathBuf::from))
            .filter(|dir| arg.is_none() && dir.join("story.txt").is_file())
            .unwrap_or(cwd);
        let story_path = match &arg {
            Some(p) if !p.starts_with('-') => {
                let p = PathBuf::from(p);
                if p.is_absolute() { p } else { root.join(p) }
            }
            _ => root.join("story.txt"),
        };
        let root = story_path.parent()
            .filter(|dir| dir.join("assets").is_dir() || dir.join("theme.toml").is_file())
            .unwrap_or(&root);
        let theme_path = root.join("theme.toml");
        let theme = Theme::load(&theme_path);
        let disk = std::fs::read_to_string(&story_path);
        let saved_entry = disk.as_ref().ok().cloned();
        let (script_text, script_error, script) = match disk {
            Ok(t) => match script::parse_project(&story_path, &t) {
                Ok(s) => (t, String::new(), s),
                Err(e) => (t.clone(), e, script::parse_script(DEMO_SCRIPT).unwrap()),
            },
            Err(_) => (
                DEMO_SCRIPT.to_string(),
                format!("找不到剧本 {:?}，已加载后备示例", story_path),
                script::parse_script(DEMO_SCRIPT).unwrap(),
            ),
        };
        let mut app = Self::from_script(story_path, theme_path, theme, script_text, script_error, script);
        app.saved_entry = saved_entry;
        if !CREATOR && !app.script_error.is_empty() {
            app.script = script::parse_script("故事加载失败，请检查游戏文件是否完整。").unwrap();
        }
        app
    }

    fn from_script(story_path: PathBuf, theme_path: PathBuf, theme: Theme,
                   script_text: String, script_error: String, script: script::Script) -> Self {
        let script_warnings = script.lint();
        App {
            saved_entry: Some(script_text.clone()),
            script_text,
            script_error,
            script_warnings,
            script,
            theme,
            idx: 0,
            returns: Vec::new(),
            entered_idx: None,
            bg_editor: Default::default(),
            background: "sunset".into(),
            prev_background: "sunset".into(),
            bg_changed_at: -10.0,
            chars: BTreeMap::new(),
            favs: HashMap::new(),
            fav_popup: None,
            backlog: Vec::new(),
            revealed: 0.0,
            last_time: 0.0,
            auto: false,
            auto_timer: 0.0,
            skip: false,
            package: None,
            music: music::Music::new(theme_path.with_file_name("assets/music")),
            show_editor: CREATOR,
            show_backlog: false,
            status: "空格或点击继续 · B 回顾 · M 歌单".into(),
            masks: HashMap::new(),
            textures: HashMap::new(),
            story_path,
            theme_path,
        }
    }

    // ---------- 剧本运行时 ----------

    fn current_text(&self) -> Option<(Option<String>, String)> {
        match self.script.steps.get(self.idx) {
            Some(Step::Say { speaker, text }) => Some((Some(speaker.clone()), text.clone())),
            Some(Step::Narrate(t)) => Some((None, t.clone())),
            _ => None,
        }
    }
    fn current_choice(&self) -> Option<Vec<(String, String)>> {
        match self.script.steps.get(self.idx) {
            Some(Step::Choice(o)) => Some(o.clone()),
            _ => None,
        }
    }
    fn is_end(&self) -> bool {
        self.idx >= self.script.steps.len()
    }
    fn fully_revealed(&self) -> bool {
        match self.current_text() {
            Some((_, t)) => self.revealed as usize >= t.chars().count(),
            None => true,
        }
    }

    /// 顺序执行直到遇见需要停下的步骤（台词/旁白/选项/结尾）。bg/char/jump 全在这里一口气跑完。
    fn apply_until_text(&mut self, now: f64) {
        let mut budget = self.script.steps.len().saturating_mul(4).max(4096);
        loop {
            let Some(step) = self.script.steps.get(self.idx).cloned() else { break };
            if budget == 0 || self.returns.len() > 128 {
                self.script_error = format!("{}：可能存在无限跳转或调用过深", self.script.location(self.script.step_lines[self.idx]));
                self.show_editor = CREATOR;
                self.status = "剧情无法继续，请重新开始".into();
                self.idx = self.script.steps.len();
                self.returns.clear();
                break;
            }
            budget -= 1;
            match step {
                Step::Call(target) => {
                    self.returns.push(self.idx + 1);
                    self.idx = self.script.labels[&target];
                }
                Step::Return => {
                    self.idx = self.returns.pop().unwrap_or(self.script.steps.len());
                }
                Step::End => {
                    self.returns.clear();
                    self.idx = self.script.steps.len();
                }
                Step::Face { id, expr } => {
                    if let Some(c) = self.chars.get_mut(&id) { c.expr = expr; }
                    self.idx += 1;
                }
                Step::Background(name) => {
                    self.bg_editor = Default::default();
                    self.bg_editor.step = Some(self.idx);
                    if name != self.background {
                        self.prev_background = self.background.clone();
                        self.background = name;
                        self.bg_changed_at = now;
                    }
                    self.idx += 1;
                }
                Step::ShowChar { id, expr, pos } => {
                    self.chars
                        .entry(id.clone())
                        .and_modify(|c| {
                            c.expr = expr.clone();
                            c.pos = pos.clone();
                        })
                        .or_insert(CharState { expr, pos, entered_at: now });
                    self.idx += 1;
                }
                Step::HideChar(id) => {
                    self.chars.remove(&id);
                    self.idx += 1;
                }
                Step::Label(_) => self.idx += 1,
                Step::Jump(target) => {
                    if let Some(&p) = self.script.labels.get(&target) {
                        self.idx = p;
                    } else {
                        self.idx = self.script.steps.len();
                    }
                }
                Step::Fav { id, amount, is_set } => {
                    let old = *self.favs.get(&id).unwrap_or(&0);
                    let new = if is_set { amount } else { old.saturating_add(amount) }.clamp(0, 100);
                    self.favs.insert(id.clone(), new);
                    let delta = new - old;
                    if delta != 0 {
                        self.fav_popup = Some((id.clone(), delta, now));
                        self.backlog.push((
                            String::new(),
                            format!("♥ {} 好感度 {:+}（现在 {}）", id, delta, new),
                        ));
                    }
                    self.idx += 1;
                }
                Step::IfFav { id, op, value, target } => {
                    let v = *self.favs.get(&id).unwrap_or(&0);
                    let ok = match op.as_str() {
                        "<" => v < value,
                        "<=" => v <= value,
                        ">" => v > value,
                        ">=" => v >= value,
                        "==" => v == value,
                        "!=" => v != value,
                        _ => false,
                    };
                    if ok {
                        if let Some(&p) = self.script.labels.get(&target) {
                            self.idx = p;
                        } else {
                            self.idx = self.script.steps.len();
                        }
                    } else {
                        self.idx += 1;
                    }
                }
                Step::Say { speaker, text } => {
                    if self.entered_idx != Some(self.idx) {
                        self.backlog.push((speaker, text));
                        self.entered_idx = Some(self.idx);
                        self.revealed = 0.0;
                    }
                    break;
                }
                Step::Narrate(text) => {
                    if self.entered_idx != Some(self.idx) {
                        self.backlog.push((String::new(), text));
                        self.entered_idx = Some(self.idx);
                        self.revealed = 0.0;
                    }
                    break;
                }
                Step::Choice(_) => {
                    self.skip = false;
                    self.auto_timer = 0.0;
                    break;
                }
            }
        }
    }

    fn advance(&mut self, now: f64) {
        if self.is_end() || self.current_choice().is_some() {
            return;
        }
        if !self.fully_revealed() {
            if let Some((_, t)) = self.current_text() {
                self.revealed = t.chars().count() as f32;
            }
            return;
        }
        self.entered_idx = None;
        self.auto_timer = 0.0;
        self.idx += 1;
        self.apply_until_text(now);
    }

    fn choose(&mut self, target: &str, now: f64) {
        let title = self.current_choice().unwrap_or_default().into_iter()
            .find(|(_, label)| label == target).map(|(title, _)| title)
            .unwrap_or_else(|| target.to_owned());
        if let Some(&p) = self.script.labels.get(target) {
            self.idx = p;
            self.skip = false;
            self.entered_idx = None;
            self.backlog.push((String::new(), format!("★ 选择：{}", title)));
            self.apply_until_text(now);
        }
    }

    fn restart(&mut self, now: f64) {
        self.auto = false;
        self.skip = false;
        self.auto_timer = 0.0;
        self.idx = 0;
        self.entered_idx = None;
        self.bg_editor = Default::default();
        self.returns.clear();
        self.chars.clear();
        self.favs.clear();
        self.fav_popup = None;
        self.backlog.clear();
        self.background = "sunset".into();
        self.prev_background = "sunset".into();
        self.bg_changed_at = now;
        self.apply_until_text(now);
    }

    // 外部编辑和 F1 共用一个入口文件。只在本地没有修改时自动接收外部版本。
    fn sync_entry(&mut self, save: bool) -> Result<(), String> {
        let disk = match std::fs::read_to_string(&self.story_path) {
            Ok(text) => Some(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(format!("读取入口剧本失败：{e}")),
        };
        let local = Some(&self.script_text);
        if disk.as_ref() != self.saved_entry.as_ref() && disk.as_ref() != local {
            if self.saved_entry.as_ref() != local {
                return Err("磁盘和编辑器都有改动，已保留两份。请先复制编辑内容，再重新打开游戏合并。".into());
            }
            if save { return Err("入口文件已在外部修改，未覆盖。请点「重载并预览」。".into()); }
            self.script_text = disk.clone().ok_or("入口剧本已移走，已保留编辑内容")?;
        }
        if save {
            std::fs::write(&self.story_path, &self.script_text).map_err(|e| format!("保存失败：{e}"))?;
            self.saved_entry = Some(self.script_text.clone());
        } else {
            self.saved_entry = disk;
        }
        Ok(())
    }

    fn reload_script_from_text(&mut self, now: f64) {
        if let Err(e) = self.sync_entry(false) {
            self.script_error = e;
            return;
        }
        match script::parse_project(&self.story_path, &self.script_text) {
            Ok(s) => {
                self.script_warnings = s.lint();
                self.script = s;
                self.script_error.clear();
                self.textures.clear();
                self.masks.clear();
                self.restart(now);
                self.status = if self.script_warnings.is_empty() {
                    "★ 剧本已重载，条规检查通过".into()
                } else {
                    format!("★ 剧本已重载，{} 条条规提醒见编辑器", self.script_warnings.len())
                };
            }
            Err(e) => self.script_error = e,
        }
    }

    // ---------- 存档（纯文本，故意简单） ----------

    fn save_game(&mut self) {
        let mut s = format!("idx={}\nbackground={}\n", self.idx, self.background);
        if let Some(i) = self.bg_editor.step {
            s.push_str(&format!("bg_step={i}\n"));
        }
        for addr in &self.returns {
            s.push_str(&format!("return={}\n", addr));
        }
        for (id, c) in &self.chars {
            s.push_str(&format!("char {} {} {}\n", id, c.expr, c.pos));
        }
        let mut fav_ids: Vec<&String> = self.favs.keys().collect();
        fav_ids.sort();
        for id in fav_ids {
            s.push_str(&format!("fav {} {}\n", id, self.favs[id]));
        }
        let p = self.story_path.parent().unwrap_or(&PathBuf::from(".")).join("save1.txt");
        match std::fs::write(&p, s) {
            Ok(_) => self.status = "★ 已存档 save1.txt".into(),
            Err(e) => self.status = format!("存档失败：{}", e),
        }
    }

    fn load_game(&mut self, now: f64) {
        let p = self.story_path.parent().unwrap_or(&PathBuf::from(".")).join("save1.txt");
        let Ok(text) = std::fs::read_to_string(&p) else {
            self.status = "★ 没有存档（save1.txt）".into();
            return;
        };
        self.auto = false;
        self.skip = false;
        self.auto_timer = 0.0;
        self.bg_editor = Default::default();
        self.returns.clear();
        self.chars.clear();
        self.favs.clear();
        self.fav_popup = None;
        self.backlog.clear();
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("idx=") {
                self.idx = v.trim().parse().unwrap_or(0);
            } else if let Some(v) = line.strip_prefix("bg_step=") {
                if let Ok(i) = v.parse::<usize>() {
                    if let Some(Step::Background(name)) = self.script.steps.get(i) {
                        self.bg_editor.step = Some(i);
                        self.background = name.clone();
                        self.prev_background = name.clone();
                    }
                }
            } else if let Some(v) = line.strip_prefix("return=") {
                if let Ok(addr) = v.parse::<usize>() {
                    if addr <= self.script.steps.len() { self.returns.push(addr); }
                }
            } else if let Some(v) = line.strip_prefix("background=") {
                self.background = v.trim().into();
                self.prev_background = self.background.clone();
            } else if let Some(rest) = line.strip_prefix("fav ") {
                let mut it = rest.split_whitespace();
                if let (Some(id), Some(v)) = (it.next(), it.next()) {
                    if let Ok(n) = v.parse::<i32>() {
                        self.favs.insert(id.to_string(), n.clamp(0, 100));
                    }
                }
            } else if let Some(rest) = line.strip_prefix("char ") {
                let mut it = rest.split_whitespace();
                if let Some(id) = it.next() {
                    self.chars.insert(
                        id.to_string(),
                        CharState {
                            expr: it.next().unwrap_or("normal").into(),
                            pos: it.next().unwrap_or("center").into(),
                            entered_at: now,
                        },
                    );
                }
            }
        }
        if self.idx >= self.script.steps.len() {
            self.idx = self.script.steps.len();
        }
        self.entered_idx = None;
        self.revealed = 0.0;
        self.apply_until_text(now);
        // 读档后把当前台词直接显全，不用等打字机
        if let Some((_, t)) = self.current_text() {
            self.revealed = t.chars().count() as f32;
        }
        self.status = "★ 已读档".into();
    }

    // ---------- 素材纹理 ----------

    fn get_texture(&mut self, ctx: &egui::Context, key: &str) -> Option<(TextureHandle, [usize; 2])> {
        if let Some(v) = self.textures.get(key) {
            return v.clone();
        }
        let path = self.theme_path.parent().unwrap_or(std::path::Path::new(".")).join(key);
        let bytes = match &mut self.package {
            Some(pak) => pak.read(key),
            None => std::fs::read(path).ok(),
        };
        let loaded = bytes.and_then(|data| {
            let img = image::load_from_memory(&data).ok()?;
            let rgba = img.to_rgba8();
            let (w, h) = (rgba.width() as usize, rgba.height() as usize);
            if key.starts_with("assets/chars/") {
                self.masks.insert(key.into(), rgba.pixels().map(|p| p[3] >= 32).collect());
            }
            let color = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
            Some((ctx.load_texture(key, color, egui::TextureOptions::default()), [w, h]))
        });
        self.textures.insert(key.to_string(), loaded.clone());
        loaded
    }

    fn char_texture_candidates(&self, id: &str, expr: &str) -> Vec<String> {
        let mut v = vec![format!("assets/chars/{}_{}.png", id, expr)];
        for e in ["png", "jpg", "jpeg", "webp"] {
            v.push(format!("assets/chars/{}.{}", id, e));
        }
        v.push(format!("assets/chars/{}_normal.png", id));
        v
    }
    fn find_char_texture(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        expr: &str,
    ) -> Option<(String, TextureHandle, [usize; 2])> {
        for c in self.char_texture_candidates(id, expr) {
            if let Some((handle, size)) = self.get_texture(ctx, &c) {
                return Some((c, handle, size));
            }
        }
        None
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = ctx.input(|i| i.time);
        let dt = ((now - self.last_time).clamp(0.0, 0.1)) as f32;
        self.last_time = now;

        self.apply_until_text(now);

        // 打字机
        let speed = self.theme.typewriter_speed;
        if speed <= 0.0 {
            self.revealed = f32::MAX;
        } else if !self.fully_revealed() {
            self.revealed += dt * speed;
            ctx.request_repaint();
        }
        // 背景交叉淡化 / 角色动画期间持续刷新，保证流畅
        if now - self.bg_changed_at < 0.7 {
            ctx.request_repaint();
        }
        if self.chars.values().any(|c| now - c.entered_at < 0.4) {
            ctx.request_repaint();
        }
        if self.fav_popup.as_ref().map(|(_, _, at)| now - at < 1.8).unwrap_or(false) {
            ctx.request_repaint();
        }
        // 自动播放 & 跳过
        if self.is_end() {
            self.skip = false;
            self.auto = false;
        }
        if self.auto && !self.music.open && !self.show_backlog && !self.show_editor && !self.is_end() && self.current_choice().is_none() && self.fully_revealed() {
            ctx.request_repaint();
            self.auto_timer += dt;
            if self.auto_timer > 1.1 {
                self.advance(now);
            }
        }
        if self.skip && !self.music.open && !self.show_backlog && !self.show_editor && !self.is_end() && self.current_choice().is_none() {
            for _ in 0..2000 {
                self.revealed = 1e9;
                let before = self.idx;
                self.advance(now);
                if self.idx == before || self.current_choice().is_some() || self.is_end() {
                    break;
                }
            }
            ctx.request_repaint();
        }

        // 快捷键（文本框聚焦时把键盘让给输入框）
        if !ctx.wants_keyboard_input() {
            if !self.music.open && !self.show_backlog && ctx.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter)) {
                self.advance(now);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::M)) {
                self.music.toggle();
            }
            if CREATOR && ctx.input(|i| i.key_pressed(egui::Key::F1)) {
                self.show_editor = !self.show_editor;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::B)) {
                self.show_backlog = !self.show_backlog;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.music.open = false;
            self.show_editor = false;
            self.show_backlog = false;
        }
        // 点击空白推进（选项/面板打开时不推）
        if ctx.input(|i| i.pointer.primary_clicked())
            && !self.show_editor
            && !self.music.open
            && !self.show_backlog
            && self.current_choice().is_none()
            && !self.is_end()
        {
            if let Some(p) = ctx.input(|i| i.pointer.interact_pos()) {
                if p.y > 56.0 {
                    self.advance(now);
                }
            }
        }

        // ---------- 顶部工具条 ----------
        egui::TopBottomPanel::top("topbar")
            .exact_height(44.0)
            .frame(egui::Frame {
                fill: self.theme.textbox_fill(),
                inner_margin: egui::Margin::symmetric(10.0, 6.0),
                ..Default::default()
            })
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(TITLE).strong().color(self.theme.accent).size(16.0));
                    if ui.button("回顾 B").clicked() { self.show_backlog = !self.show_backlog; }
                    if ui.button("歌单 M").clicked() { self.music.toggle(); }
                    if CREATOR && ui.button(if self.show_editor { "UI编辑器 开" } else { "UI编辑器 F1" }).clicked() {
                        self.show_editor = !self.show_editor;
                    }
                    if ui.button(if self.auto { "自动 ▶" } else { "自动" }).clicked() { self.auto = !self.auto; }
                    if ui.button(if self.skip { "跳过 ≫" } else { "跳过" }).clicked() { self.skip = !self.skip; }
                    if ui.button("保存").clicked() { self.save_game(); }
                    if ui.button("读取").clicked() { self.load_game(now); }
                    if ui.button("重开").clicked() { self.restart(now); }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(&self.status).color(Color32::from_gray(190)).size(12.0));
                    });
                });
            });

        // ---------- 右侧编辑器（UI 模板 + 剧本） ----------
        if CREATOR && self.show_editor {
            egui::SidePanel::right("editor")
                .default_width(340.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        if ui.button("导出玩家版（已保存内容）").clicked() {
                            let root = self.theme_path.parent().unwrap();
                            let out = (1..).map(|i| root.join(format!("玩家版-{i}"))).find(|p| !p.exists()).unwrap();
                            let player = std::env::current_exe().unwrap().with_file_name("rust-galgame-engine.exe");
                            self.status = match package::export(&self.story_path, root, &out, &player) {
                                Ok(()) => format!("已导出到 {}", out.file_name().unwrap().to_string_lossy()),
                                Err(e) => format!("导出失败：{e}"),
                            };
                        }
                        self.background_panel(ui);
                        ui.heading("UI 模板编辑器 ★");
                        ui.label("拖动即时预览；满意后保存到 theme.toml");
                        ui.separator();
                        ui.label(RichText::new("一键预设").strong());
                        egui::Grid::new("presets").num_columns(3).show(ui, |ui| {
                            for (i, (name, preset)) in Theme::presets().into_iter().enumerate() {
                                if ui.button(name).clicked() {
                                    self.theme = preset;
                                    self.status = format!("★ 已应用预设：{}", name);
                                }
                                if i % 3 == 2 { ui.end_row(); }
                            }
                        });
                        // themes/ 目录里的模板文件：丢 .toml 进去就会出现在这里
                        ui.label(RichText::new("themes/ 模板文件").strong());
                        {
                            let theme_dir = self
                                .story_path
                                .parent()
                                .map(|p| p.join("themes"))
                                .unwrap_or_else(|| PathBuf::from("themes"));
                            let mut files: Vec<PathBuf> = std::fs::read_dir(&theme_dir)
                                .map(|rd| {
                                    rd.flatten()
                                        .map(|e| e.path())
                                        .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
                                        .collect()
                                })
                                .unwrap_or_default();
                            files.sort();
                            if files.is_empty() {
                                ui.label(RichText::new("把 .toml 主题文件放进 themes/ 就会列在这里").small());
                            }
                            for p in &files {
                                let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("theme").to_string();
                                if ui.button(&stem).clicked() {
                                    self.theme = Theme::load(p);
                                    self.status = format!("★ 已加载 themes/{}.toml", stem);
                                }
                            }
                        }
                        ui.separator();
                        let t = &mut self.theme;
                        ui.color_edit_button_srgba(&mut t.accent);
                        ui.label("主色 accent（名字牌/按钮/箭头）");
                        ui.color_edit_button_srgba(&mut t.textbox_color);
                        ui.label("对话框底色 textbox_color");
                        ui.add(egui::Slider::new(&mut t.textbox_opacity, 0.15..=1.0).text("对话框透明度"));
                        ui.add(egui::Slider::new(&mut t.textbox_height, 90.0..=280.0).text("对话框高度"));
                        ui.add(egui::Slider::new(&mut t.textbox_margin, 0.0..=80.0).text("边距"));
                        ui.add(egui::Slider::new(&mut t.corner_radius, 0.0..=36.0).text("全局圆角"));
                        ui.add(egui::Slider::new(&mut t.text_size, 14.0..=40.0).text("正文字号"));
                        ui.add(egui::Slider::new(&mut t.name_size, 12.0..=36.0).text("名字字号"));
                        ui.add(egui::Slider::new(&mut t.choice_size, 14.0..=36.0).text("选项字号"));
                        ui.add(egui::Slider::new(&mut t.typewriter_speed, 0.0..=200.0).text("打字机速度（0=全显）"));
                        ui.add(egui::Slider::new(&mut t.dim_bg, 0.0..=0.6).text("背景压暗"));
                        ui.checkbox(&mut t.show_indicator, "显示继续箭头 ▼");
                        ui.checkbox(&mut t.show_petals, "飘落花瓣");
                        ui.checkbox(&mut t.animations, "入场动画");
                        if ui.button("★ 保存 theme.toml").clicked() {
                            match self.theme.save(&self.theme_path) {
                                Ok(_) => self.status = "★ theme.toml 已保存".into(),
                                Err(e) => self.status = format!("保存失败：{}", e),
                            }
                        }
                        if ui.button("重载 theme.toml").clicked() {
                            self.theme = Theme::load(&self.theme_path);
                            self.status = "★ theme.toml 已重载".into();
                        }
                        ui.separator();
                        ui.label(RichText::new("剧本编辑器").strong());
                        ui.label("重载会保留编辑框里的改动，重新读取支线和图片。");
                        ui.collapsing("跳到故事线", |ui| {
                            ui.label("按上次重载的内容预览，保留当前场景和好感度，清空返回记录。");
                            let mut labels: Vec<_> = self.script.labels.iter().collect();
                            labels.sort_by_key(|(_, idx)| **idx);
                            let mut selected = None;
                            for (name, &idx) in labels {
                                let loc = self.script.location(self.script.step_lines[idx]);
                                if ui.button(format!("▶ {} · {}", name, loc)).clicked() {
                                    selected = Some(idx);
                                }
                            }
                            if let Some(idx) = selected {
                                self.auto = false;
                                self.skip = false;
                                self.idx = idx;
                                self.entered_idx = None;
                                self.returns.clear();
                                self.apply_until_text(now);
                            }
                        });
                        ui.collapsing("剧本速查", |ui| {
                            ui.monospace("face yuki shy     换表情\ncall memory       插入支线\nreturn            返回调用处\njump ending       跳转\nend               结束全剧\ninclude routes/weekend.txt");
                        });
                        ui.label(RichText::new("当前好感度（改剧本 fav 行，这里只读）").strong());
                        if self.favs.is_empty() {
                            ui.label(RichText::new("暂无：所有角色默认 0").small());
                        } else {
                            let mut ids: Vec<&String> = self.favs.keys().collect();
                            ids.sort();
                            for id in ids {
                                ui.label(RichText::new(format!("♥ {}：{}", id, self.favs[id])).color(self.theme.accent));
                            }
                        }
                        egui::ScrollArea::vertical()
                            .id_salt("script_edit")
                            .max_height(260.0)
                            .show(ui, |ui| {
                                ui.add(
                                    egui::TextEdit::multiline(&mut self.script_text)
                                        .desired_width(f32::INFINITY)
                                        .font(egui::TextStyle::Monospace),
                                );
                            });
                        if !self.script_error.is_empty() {
                            ui.label(RichText::new(&self.script_error).color(Color32::from_rgb(255, 110, 110)));
                        }
                        for w in &self.script_warnings {
                            ui.label(RichText::new(w).color(Color32::from_rgb(255, 200, 90)).size(12.0));
                        }
                        ui.horizontal(|ui| {
                            if ui.button("保存入口剧本").clicked() {
                                match self.sync_entry(true) {
                                    Ok(_) => {
                                        self.script_error.clear();
                                        self.status = "★ 入口剧本已保存".into();
                                    }
                                    Err(e) => self.script_error = e,
                                }
                            }
                            if ui.button("★ 重载并预览").clicked() {
                                self.reload_script_from_text(now);
                            }
                        });
                        ui.separator();
                        ui.label(RichText::new("素材：图片放 assets/bg/ 或 assets/chars/，文件名=背景名/角色id").small());
                        ui.label(RichText::new("快捷键：空格/点击推进 · F1 编辑器 · B 回顾 · Esc 关闭面板").small());
                    });
                });
        }

        if !self.show_editor {
            self.bg_editor.close();
        }

        // ---------- 主画面 ----------
        let stage_rect = ctx.available_rect();
        egui::CentralPanel::default()
            .frame(egui::Frame { fill: Color32::BLACK, ..Default::default() })
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);

                // 背景：上一张淡出、新一张淡入（0.6 秒交叉淡化）
                let fade = if self.theme.animations {
                    ((now - self.bg_changed_at) / 0.6).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                let prev_name = self.prev_background.clone();
                let cur_name = self.bg_editor.preview.clone().unwrap_or_else(|| self.background.clone());
                if fade < 1.0 && prev_name != cur_name {
                    let prev_tex = self.find_named_bg_texture(ctx, &prev_name);
                    draw_background(&painter, rect, &prev_name, prev_tex, 1.0);
                }
                let cur_tex = self.find_named_bg_texture(ctx, &cur_name);
                draw_background(&painter, rect, &cur_name, cur_tex, fade);

                // 压暗背景（让对话框更清晰），程度在主题里调
                if self.theme.dim_bg > 0.01 {
                    let a = (self.theme.dim_bg * 255.0) as u8;
                    painter.rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(a));
                }

                // 花瓣
                if self.theme.show_petals {
                    draw_petals(&painter, rect, now);
                }

                // 角色
                let speaker_lower = self
                    .current_text()
                    .and_then(|(s, _)| s)
                    .map(|s| s.to_lowercase());
                let char_list: Vec<(String, CharState)> =
                    self.chars.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                let bottom_y = rect.bottom() - self.theme.textbox_height * 0.35;
                let pointer = ctx.pointer_hover_pos().filter(|p| {
                    rect.contains(*p) && !self.music.open && !self.show_backlog && self.current_choice().is_none()
                        && (self.is_end() || p.y < rect.bottom() - self.theme.textbox_height - self.theme.textbox_margin)
                });
                for (id, c) in &char_list {
                    let speaking = speaker_lower
                        .as_ref()
                        .map(|s| s == &id.to_lowercase())
                        .unwrap_or(false);
                    let tex = self.find_char_texture(ctx, id, &c.expr);
                    draw_character(&painter, rect, bottom_y, id, c, speaking, tex, now,
                        self.theme.animations, |key, r, size| {
                            let p = pointer?;
                            if !sprite_hit(r, size, self.masks.get(key)?, p) { return None; }
                            let specific = format!("assets/chars/{}_{}_touch.png", id, c.expr);
                            self.get_texture(ctx, &specific)
                                .or_else(|| self.get_texture(ctx, &format!("assets/chars/{}_touch.png", id)))
                                .map(|(handle, _)| handle)
                        });
                }

                // 好感度变化飘字（1.8 秒淡出；只用主色，不加多余装饰，样式归创作者）
                if let Some((fid, delta, at)) = &self.fav_popup {
                    let age = (now - at) as f32;
                    if age < 1.8 {
                        let alpha = if age > 1.3 { (1.8 - age) / 0.5 } else { 1.0 };
                        let txt = format!("♥ {} {:+}", fid, delta);
                        let cx = rect.center().x;
                        let cy = rect.top() + 112.0 - age * 10.0;
                        painter.text(
                            Pos2::new(cx, cy),
                            Align2::CENTER_CENTER,
                            &txt,
                            FontId::proportional(24.0),
                            alpha_of(self.theme.accent, alpha),
                        );
                    }
                }

                // 本帧有动画就继续要重绘
                if self.theme.animations && (fade < 1.0 || self.theme.show_petals) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                }
            });

        // ---------- 选项 ----------
        if let Some(options) = self.current_choice().filter(|_| !self.music.open) {
            let radius = self.theme.corner_radius;
            let fill = self.theme.textbox_fill();
            let mut chosen: Option<String> = None;
            Area::new(Id::new("choices"))
                .anchor(Align2::CENTER_CENTER, stage_rect.center() - ctx.screen_rect().center())
                .show(ctx, |ui| {
                    // 平板选项：无外框无描边，按钮和对话框同底色，画面只剩字
                    egui::Frame {
                        inner_margin: egui::Margin::same(18.0),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            for (text, target) in &options {
                                let btn = egui::Button::new(
                                    RichText::new(text).size(self.theme.choice_size).color(Color32::WHITE),
                                )
                                .fill(fill)
                                .rounding(Rounding::same(radius))
                                .min_size(Vec2::new(380.0, 54.0));
                                if ui.add(btn).clicked() {
                                    chosen = Some(target.clone());
                                }
                                ui.add_space(8.0);
                            }
                        });
                    });
                });
            if let Some(t) = chosen {
                self.choose(&t, now);
            }
        }

        // ---------- 对话框 ----------
        if !self.is_end() && self.current_choice().is_none() {
            if let Some((speaker, full_text)) = self.current_text() {
                let shown: String = full_text
                    .chars()
                    .take(self.revealed as usize)
                    .collect();
                let accent = self.theme.accent;
                let th = self.theme.clone();
                let stage = stage_rect;
                let width = (stage.width() - th.textbox_margin * 2.0).max(100.0);
                Area::new(Id::new("textbox"))
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(stage.center().x - ctx.screen_rect().center().x, -th.textbox_margin))
                    .show(ctx, |ui| {
                        ui.set_width(width);
                        ui.set_height(th.textbox_height);
                        egui::Frame {
                            fill: th.textbox_fill(),
                            rounding: Rounding::same(th.corner_radius),
                            inner_margin: egui::Margin::same(20.0),
                            ..Default::default()
                        }
                        .show(ui, |ui| {
                            // 文字逐字显示时也要撑满背景，避免底框随字数跳动。
                            ui.set_min_size(Vec2::new(width - 40.0, th.textbox_height - 40.0));
                            if let Some(name) = &speaker {
                                // 名字只是一行主色字，不做胶囊色块
                                ui.label(
                                    RichText::new(name).strong().size(th.name_size).color(accent),
                                );
                                ui.add_space(6.0);
                            }
                            ui.label(
                                RichText::new(&shown).size(th.text_size).color(
                                    if th.textbox_color.r() as u16 + th.textbox_color.g() as u16 + th.textbox_color.b() as u16 > 470 {
                                        Color32::from_rgb(35, 30, 25)
                                    } else {
                                        Color32::from_gray(245)
                                    },
                                ),
                            );
                            if th.show_indicator && self.fully_revealed() {
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        let bounce = ((now * 3.0).sin() * 2.0) as f32;
                                        ui.add_space(-bounce.max(0.0));
                                        ui.label(RichText::new("▼").color(accent).size(18.0));
                                    },
                                );
                            }
                        });
                    });
            }
        }

        // ---------- 结尾 ----------
        if self.is_end() && !self.music.open {
            let accent = self.theme.accent;
            Area::new(Id::new("the_end"))
                .anchor(Align2::CENTER_CENTER, stage_rect.center() - ctx.screen_rect().center())
                .show(ctx, |ui| {
                    egui::Frame {
                        fill: self.theme.textbox_fill(),
                        rounding: Rounding::same(self.theme.corner_radius),
                        inner_margin: egui::Margin::same(28.0),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("— 全剧终 — ★").size(30.0).strong().color(Color32::WHITE));
                            ui.add_space(10.0);
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("重新开始").size(20.0).color(Color32::WHITE))
                                        .fill(accent.gamma_multiply(0.85))
                                        .rounding(Rounding::same(self.theme.corner_radius))
                                        .min_size(Vec2::new(200.0, 48.0)),
                                )
                                .clicked()
                            {
                                self.restart(now);
                            }
                        });
                    });
                });
        }

        self.music.update(ctx);

        // ---------- 回顾 ----------
        if self.show_backlog {
            let mut close = false;
            egui::Window::new("回顾 Backlog")
                .default_width(540.0)
                .default_height(440.0)
                .show(ctx, |ui| {
                    if ui.button("关闭").clicked() {
                        close = true;
                    }
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (who, text) in &self.backlog {
                            ui.horizontal_wrapped(|ui| {
                                if !who.is_empty() {
                                    ui.label(RichText::new(who).strong().color(self.theme.accent));
                                    ui.label("：");
                                }
                                ui.label(text);
                            });
                            ui.separator();
                        }
                        if self.backlog.is_empty() {
                            ui.label("还没有对话记录");
                        }
                    });
                });
            if close {
                self.show_backlog = false;
            }
        }
    }
}

impl App {
    fn find_named_bg_texture(
        &mut self,
        ctx: &egui::Context,
        name: &str,
    ) -> Option<(TextureHandle, [usize; 2])> {
        for c in background::candidates(name) {
            if let Some(t) = self.get_texture(ctx, &c) {
                return Some(t);
            }
        }
        None
    }
}

// ---------- 绘制辅助 ----------

fn alpha_of(c: Color32, alpha: f32) -> Color32 {
    let a = ((c.a() as f32) * alpha.clamp(0.0, 1.0)) as u8;
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), a)
}
fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let m = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(a.r(), b.r()), m(a.g(), b.g()), m(a.b(), b.b()))
}
fn with_alpha_mul(c: Color32, t: f32) -> Color32 {
    alpha_of(c, t)
}

fn bg_palette(name: &str) -> (Color32, Color32) {
    match name.to_lowercase().as_str() {
        "sunset" | "evening" | "夕阳" => (Color32::from_rgb(0xff, 0x9a, 0x76), Color32::from_rgb(0x6b, 0x3a, 0x7d)),
        "night" | "star" | "夜" => (Color32::from_rgb(0x0b, 0x10, 0x2e), Color32::from_rgb(0x2a, 0x1e, 0x4f)),
        "classroom" | "school" | "教室" => (Color32::from_rgb(0xbf, 0xe3, 0xf2), Color32::from_rgb(0xf7, 0xe8, 0xc8)),
        "cafe" | "coffee" | "咖啡" => (Color32::from_rgb(0x8a, 0x5a, 0x3b), Color32::from_rgb(0xd9, 0xb0, 0x7c)),
        "rain" | "雨" => (Color32::from_rgb(0x5a, 0x6b, 0x7d), Color32::from_rgb(0x9a, 0xae, 0xb8)),
        "park" | "garden" | "公园" => (Color32::from_rgb(0x8e, 0xd0, 0xf5), Color32::from_rgb(0x7c, 0xc6, 0x7a)),
        "library" | "图书" => (Color32::from_rgb(0x5b, 0x43, 0x2e), Color32::from_rgb(0xa8, 0x7c, 0x50)),
        _ => (Color32::from_rgb(0x3a, 0x2a, 0x5e), Color32::from_rgb(0x9a, 0x5a, 0x8e)),
    }
}

fn draw_background(
    painter: &egui::Painter,
    rect: Rect,
    name: &str,
    tex: Option<(TextureHandle, [usize; 2])>,
    alpha: f32,
) {
    if let Some((handle, _size)) = tex {
        painter.image(
            handle.id(),
            rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            with_alpha_mul(Color32::WHITE, alpha),
        );
        return;
    }
    let (top, bottom) = bg_palette(name);
    let bands = 28;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let y0 = rect.top() + rect.height() * (i as f32 / bands as f32);
        let y1 = rect.top() + rect.height() * ((i + 1) as f32 / bands as f32);
        painter.rect_filled(
            Rect::from_min_max(Pos2::new(rect.left(), y0), Pos2::new(rect.right(), y1 + 1.0)),
            Rounding::ZERO,
            with_alpha_mul(lerp_color(top, bottom, t), alpha),
        );
    }
    // 主题装饰：太阳/月亮/星星/教室窗户，纯程序绘制，零素材也能好看
    let key = name.to_lowercase();
    let sun_c = Pos2::new(rect.left() + rect.width() * 0.78, rect.top() + rect.height() * 0.28);
    if key.contains("sunset") || key.contains("evening") || key.contains("夕阳") {
        painter.circle_filled(sun_c, 42.0, with_alpha_mul(Color32::from_rgb(0xff, 0xd9, 0x8a), alpha));
    } else if key.contains("night") || key.contains("star") || key.contains("夜") {
        painter.circle_filled(sun_c, 30.0, with_alpha_mul(Color32::from_rgb(0xf5, 0xef, 0xc8), alpha));
        for i in 0..40i64 {
            let x = rect.left() + rect.width() * pseudo(i * 7 + 1);
            let y = rect.top() + rect.height() * 0.45 * pseudo(i * 13 + 5);
            painter.circle_filled(Pos2::new(x, y), 1.8, with_alpha_mul(Color32::WHITE, alpha * 0.8));
        }
    } else if key.contains("classroom") || key.contains("教室") || key.contains("school") {
        for i in 0..4 {
            let x = rect.left() + rect.width() * (0.12 + i as f32 * 0.22);
            let r = Rect::from_min_size(Pos2::new(x, rect.top() + rect.height() * 0.14), Vec2::new(rect.width() * 0.14, rect.height() * 0.34));
            painter.rect_filled(r, Rounding::same(4.0), with_alpha_mul(Color32::from_rgba_unmultiplied(230, 245, 255, 200), alpha));
        }
    }
    // 底部剪影地面
    let ground = Rect::from_min_max(
        Pos2::new(rect.left(), rect.bottom() - rect.height() * 0.16),
        rect.right_bottom(),
    );
    painter.rect_filled(ground, Rounding::ZERO, with_alpha_mul(Color32::from_black_alpha(46), alpha));
}

fn pseudo(seed: i64) -> f32 {
    let v = (seed as f64 * 0.6180339887).sin().abs();
    v as f32
}

fn draw_petals(painter: &egui::Painter, rect: Rect, now: f64) {
    for i in 0..22i64 {
        let speed_x = 12.0 + (i % 5) as f32 * 4.0;
        let speed_y = 16.0 + (i % 4) as f32 * 5.0;
        let x = (pseudo(i * 3 + 11) * rect.width() + now as f32 * speed_x + ((now + i as f64) * 0.7).sin() as f32 * 12.0) % rect.width();
        let y = (pseudo(i * 5 + 2) * rect.height() + now as f32 * speed_y) % rect.height();
        let c = Pos2::new(rect.left() + x, rect.top() + y);
        painter.circle_filled(c, 3.0, Color32::from_rgba_unmultiplied(255, 183, 205, 130));
    }
}

fn id_color(id: &str) -> Color32 {
    let palette = [
        Color32::from_rgb(0xff, 0x9e, 0xc7),
        Color32::from_rgb(0x8e, 0xc8, 0xff),
        Color32::from_rgb(0xff, 0xd0, 0x8e),
        Color32::from_rgb(0xa8, 0xe6, 0xa1),
        Color32::from_rgb(0xd0, 0xa8, 0xff),
        Color32::from_rgb(0x8e, 0xe6, 0xe0),
    ];
    let h: u32 = id.bytes().map(|b| b as u32).sum();
    palette[(h as usize) % palette.len()]
}

fn expr_face(expr: &str) -> &'static str {
    match expr.to_lowercase().as_str() {
        "happy" | "smile" | "开心的" => "^_^",
        "sad" | "难过" => "T_T",
        "shy" | "害羞" => ">_<",
        "surprise" | "惊讶" => "o_o",
        "angry" | "生气" => ">_< !",
        "wink" => "^-^",
        _ => "•‿•",
    }
}

// 始终检测原表情的轮廓，触碰图尺寸或姿势变化时也不会反复切换。
fn sprite_hit(r: Rect, [w, h]: [usize; 2], mask: &[bool], p: Pos2) -> bool {
    if !r.contains(p) { return false; }
    let x = ((p.x - r.left()) / r.width() * w as f32) as usize;
    let y = ((p.y - r.top()) / r.height() * h as f32) as usize;
    x < w && y < h && mask.get(y * w + x).copied().unwrap_or(false)
}

fn draw_character(
    painter: &egui::Painter,
    area: Rect,
    bottom_y: f32,
    id: &str,
    c: &CharState,
    speaking: bool,
    tex: Option<(String, TextureHandle, [usize; 2])>,
    now: f64,
    animations: bool,
    touch: impl FnOnce(&str, Rect, [usize; 2]) -> Option<TextureHandle>,
) {
    let frac = match c.pos.to_lowercase().as_str() {
        "left" | "左" => 0.26,
        "right" | "右" => 0.74,
        _ => 0.5,
    };
    let cx = area.left() + area.width() * frac;
    let enter = if animations { ((now - c.entered_at) / 0.35).clamp(0.0, 1.0) as f32 } else { 1.0 };
    let slide = (1.0 - enter) * 26.0;
    let dim = if speaking { 1.0f32 } else { 0.62 };
    let span_h = (bottom_y - area.top()).max(200.0);

    if let Some((key, handle, [w, h])) = tex {
        let slot_h = (span_h * 0.92).min(520.0);
        let aspect = h as f32 / (w as f32).max(1.0);
        let slot_w = slot_h / aspect.max(0.05);
        let r = Rect::from_center_size(
            Pos2::new(cx, bottom_y - slot_h / 2.0 + slide),
            Vec2::new(slot_w, slot_h),
        );
        let handle = touch(&key, r, [w, h]).unwrap_or(handle);
        painter.image(
            handle.id(),
            r,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::from_rgba_unmultiplied(
                (255.0 * dim) as u8,
                (255.0 * dim) as u8,
                (255.0 * dim) as u8,
                (enter * 255.0) as u8,
            ),
        );
        return;
    }

    // 占位角色：零素材也能开工。丢一张 assets/chars/<id>.png 就自动换成立绘。
    let base = id_color(id);
    let body = Color32::from_rgba_unmultiplied(base.r(), base.g(), base.b(), (enter * 235.0 * dim) as u8);
    let dark = Color32::from_rgba_unmultiplied(
        (base.r() as f32 * 0.55) as u8,
        (base.g() as f32 * 0.55) as u8,
        (base.b() as f32 * 0.55) as u8,
        (enter * 255.0 * dim) as u8,
    );
    let skin = Color32::from_rgba_unmultiplied(255, 232, 214, (enter * 255.0 * dim) as u8);
    let body_h = span_h * 0.42;
    let body_r = Rect::from_center_size(
        Pos2::new(cx, bottom_y - body_h / 2.0 + slide),
        Vec2::new(120.0, body_h),
    );
    painter.rect_filled(body_r, Rounding::same(16.0), body);
    let head_c = Pos2::new(cx, bottom_y - body_h - 58.0 + slide);
    painter.circle_filled(head_c, 54.0, skin);
    // 头发
    painter.circle_filled(Pos2::new(head_c.x, head_c.y - 16.0), 56.0, dark);
    painter.circle_filled(Pos2::new(head_c.x, head_c.y + 4.0), 50.0, skin);
    // 脸
    painter.text(
        Pos2::new(head_c.x, head_c.y + 8.0),
        Align2::CENTER_CENTER,
        expr_face(&c.expr),
        FontId::proportional(24.0),
        Color32::from_rgba_unmultiplied(70, 50, 60, (enter * 255.0 * dim) as u8),
    );
    // 名字牌
    let name_r = Rect::from_center_size(Pos2::new(cx, bottom_y + 18.0 + slide), Vec2::new(120.0, 28.0));
    painter.rect_filled(name_r, Rounding::same(14.0), Color32::from_rgba_unmultiplied(20, 16, 28, (enter * 210.0) as u8));
    painter.text(
        Pos2::new(cx, bottom_y + 19.0 + slide),
        Align2::CENTER_CENTER,
        id,
        FontId::proportional(16.0),
        Color32::WHITE,
    );
    let _ = speaking;
}

fn load_system_cjk_font(ctx: &egui::Context) {
    let candidates = [
        r"C:\Windows\Fonts\msyh.ttc",
        r"C:\Windows\Fonts\msyh.ttf",
        r"C:\Windows\Fonts\simhei.ttf",
        r"C:\Windows\Fonts\simsun.ttc",
        r"C:\Windows\Fonts\NotoSansSC-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/System/Library/Fonts/PingFang.ttc",
    ];
    for p in candidates {
        if let Ok(bytes) = std::fs::read(p) {
            let mut defs = FontDefinitions::default();
            defs.font_data.insert("cjk".to_string(), FontData::from_owned(bytes));
            defs.families
                .get_mut(&FontFamily::Proportional)
                .unwrap()
                .insert(0, "cjk".to_string());
            defs.families
                .get_mut(&FontFamily::Monospace)
                .unwrap()
                .insert(0, "cjk".to_string());
            ctx.set_fonts(defs);
            return;
        }
    }
}

/// --new 建新游戏时落盘的最小剧本模板：跟着注释改就能写。
const NEW_GAME_STORY: &str = include_str!("../templates/story.txt");

/// --new <文件夹>：建一个能直接跑的新游戏骨架，绝不覆盖已有 story.txt。
fn scaffold_new_game(dir: &std::path::Path) -> Result<(), String> {
    let story = dir.join("story.txt");
    if story.exists() {
        return Err(format!("{} 已经有 story.txt，不覆盖（换个文件夹名）", dir.display()));
    }
    for (folder, hint) in [
        ("assets", "背景图放 bg，人物透明 PNG 放 chars。"),
        ("assets/music", include_str!("../assets/music/README.md")),
        ("assets/bg", include_str!("../assets/bg/README.md")),
        ("assets/chars", "主角立绘用 hero.png，鼠标触碰用 hero_touch.png。两张透明图保持相同位置和尺寸。"),
        ("themes", include_str!("../themes/README.md")),
        ("routes", "支线文件放这里。在 story.txt 最后写 end，再另起一行写 include routes/文件名.txt。用 jump 标签名 进入支线。"),
    ] {
        let path = dir.join(folder);
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
        let readme = path.join("README.md");
        if !readme.exists() {
            std::fs::write(readme, hint).map_err(|e| e.to_string())?;
        }
    }
    std::fs::write(&story, NEW_GAME_STORY).map_err(|e| e.to_string())?;
    Theme::default().save(&dir.join("theme.toml")).map_err(|e| e.to_string())?;
    Ok(())
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    if CREATOR && args.get(1).map(String::as_str) == Some("--export") {
        let Some(out) = args.get(2) else { eprintln!("请指定新的导出目录"); std::process::exit(2) };
        if let Err(e) = package::export("story.txt".as_ref(), ".".as_ref(), out.as_ref(), "rust-galgame-engine.exe".as_ref()) {
            eprintln!("导出失败：{e}");
            std::process::exit(2);
        }
        return Ok(());
    }
    // 发布包始终从 game.pak 播放，不接受编辑或剧本路径参数。
    let args = if !CREATOR && std::env::current_exe().is_ok_and(|p| p.with_file_name("game.pak").exists()) {
        Vec::new()
    } else { args };
    // 创作者工具：--new <文件夹> 建新游戏骨架并退出，不开窗口
    if let Some(pos) = args.iter().position(|a| a == "--new") {
        let Some(name) = args.get(pos + 1) else {
            eprintln!("用法：rust-galgame-engine.exe --new <文件夹名>");
            std::process::exit(2);
        };
        match scaffold_new_game(std::path::Path::new(name)) {
            Ok(()) => {
                println!("已新建游戏骨架：{}", name);
                println!("下一步：把 rust-galgame-engine.exe 复制到 {} 文件夹，再双击运行。", name);
                println!("改 {}/story.txt 写剧本，用创作者版预览。", name);
                return Ok(());
            }
            Err(e) => {
                eprintln!("新建失败：{}", e);
                std::process::exit(2);
            }
        }
    }
    // 创作者工具：--check [剧本路径] 只检查剧本语法并退出，不开窗口
    if args.iter().any(|a| a == "--check") {
        let path = args
            .iter()
            .skip(2)
            .find(|a| !a.starts_with('-'))
            .cloned()
            .unwrap_or_else(|| "story.txt".to_string());
        match std::fs::read_to_string(&path) {
            Ok(text) => match script::parse_project(std::path::Path::new(&path), &text) {
                Ok(s) => {
                    println!("OK: {} 步，{} 个 label：{:?}", s.steps.len(), s.labels.len(), s.labels.keys().collect::<Vec<_>>());
                    let warns = s.lint();
                    if warns.is_empty() {
                        println!("条规检查通过：没有提醒（命名/死代码/哑巴角色都正常）");
                    } else {
                        for w in &warns {
                            println!("WARN: {}", w);
                        }
                        println!("共 {} 条条规提醒（不拦截运行，规则见 docs/RULES.md）", warns.len());
                    }
                    return Ok(());
                }
                Err(e) => {
                    eprintln!("剧本错误：{}", e);
                    std::process::exit(2);
                }
            },
            Err(e) => {
                eprintln!("读不到剧本 {}：{}", path, e);
                std::process::exit(2);
            }
        }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title(TITLE)
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(|cc| {
            load_system_cjk_font(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(src: &str) -> App {
        let path = PathBuf::from("story.txt");
        let script = script::parse_project(&path, src).unwrap();
        let mut app = App::from_script(path, PathBuf::new(), Theme::default(), src.into(), String::new(), script);
        app.apply_until_text(0.0);
        app
    }

    fn next(app: &mut App) {
        app.revealed = f32::MAX;
        app.advance(1.0);
    }

    #[test]
    fn all_routes_finish_and_return_to_their_own_scene() {
        for (route, expected) in [("library", "两个人的周末"), ("park", "笑声"), ("classroom", "小小的伞")] {
            let mut app = game(include_str!("../story.txt"));
            for _ in 0..20 {
                if app.current_choice().is_some() { break; }
                next(&mut app);
            }
            assert!(app.current_choice().unwrap().iter().any(|(_, t)| t == route));
            app.choose(route, 0.0);
            for _ in 0..20 {
                if app.is_end() { break; }
                next(&mut app);
            }
            assert!(app.is_end() && app.script_error.is_empty());
            assert!(app.backlog.iter().any(|(_, t)| t.starts_with(expected)));
            assert_eq!(app.favs.get("yuki").copied().unwrap_or(0), if route == "classroom" { 0 } else { 5 });
        }
    }

    #[test]
    fn skipping_stops_at_menu_and_restart_pauses_playback() {
        let mut app = game(include_str!("../story.txt"));
        app.skip = true;
        for _ in 0..10 {
            if app.current_choice().is_some() { break; }
            next(&mut app);
        }
        assert!(!app.skip);
        app.choose("classroom", 0.0);
        assert!(app.backlog.last().unwrap().1.contains("雨"));
        assert!(app.backlog.iter().any(|(_, line)| line.contains("先回教室拿伞")));
        app.auto = true;
        app.skip = true;
        app.restart(1.0);
        assert!(!app.auto && !app.skip);
    }

    #[test]
    fn nested_save_restores_stack_and_face() {
        let mut app = game("char a normal left\ncall one\n主线\nend\nlabel one:\ncall two\n支线\nreturn\nlabel two:\nface a shy\n回忆\nreturn");
        let dir = PathBuf::from(format!("target/test-save-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        app.story_path = dir.join("story.txt");
        app.save_game();
        assert!(app.status.contains("已存档"));
        app.returns.clear();
        app.chars.clear();
        app.load_game(0.0);
        assert_eq!(app.chars["a"].expr, "shy");
        assert_eq!(app.chars["a"].pos, "left");
        next(&mut app);
        assert_eq!(app.current_text().unwrap().1, "支线");
        next(&mut app);
        assert_eq!(app.current_text().unwrap().1, "主线");
        next(&mut app);
        assert!(app.is_end());
    }

    #[test]
    fn external_edits_reload_without_overwriting_local_changes() {
        let mut app = game("原文");
        let p = PathBuf::from(format!("target/story-sync-{}.txt", std::process::id()));
        app.story_path = p.clone();
        std::fs::write(&p, "外部更新").unwrap();
        assert!(app.sync_entry(true).is_err());
        app.reload_script_from_text(0.0);
        assert_eq!(app.current_text().unwrap().1, "外部更新");
        app.script_text = "本地修改".into();
        std::fs::write(&p, "外部再改").unwrap();
        assert!(app.sync_entry(false).is_err());
        assert!(app.sync_entry(true).is_err());
        assert_eq!(app.script_text, "本地修改");
        assert_eq!(std::fs::read_to_string(p).unwrap(), "外部再改");
    }

    #[test]
    fn bad_routes_and_cycles() {
        for src in ["call unknown", "face a", "menu:\n    \"A\":\n    jump x\nlabel x:"] {
            assert!(script::parse_script(src).is_err());
        }
        for src in ["label x:\njump x", "label x:\ncall x"] {
            let app = game(src);
            assert!(app.is_end() && !app.script_error.is_empty());
        }
    }

    #[test]
    fn transparent_pixels_and_edges_do_not_trigger_touch() {
        let r = Rect::from_min_size(Pos2::new(10., 20.), Vec2::new(100., 100.));
        let hit = |x, y| sprite_hit(r, [2, 2], &[false, true, true, false], Pos2::new(x, y));
        assert!(!hit(15., 25.) && hit(90., 25.) && !hit(110., 20.) && !hit(9., 20.));
    }
}
