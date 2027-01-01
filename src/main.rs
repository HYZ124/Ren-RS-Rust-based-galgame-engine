#![cfg_attr(all(windows, not(test), not(debug_assertions)), windows_subsystem = "windows")]

mod background;
mod characters;
mod controls;
mod music;
mod package;
#[cfg(test)]
mod playback_tests;
mod script;
mod studio;
mod theme;
mod values;
mod reactions;
mod home;
mod images;
mod voice;
mod rewind;

use characters::CharState;
use controls::Tab;
use eframe::egui;
use egui::{
    Align2, Area, Color32, Rounding, FontData, FontDefinitions, FontFamily, FontId, Id,
    Pos2, Rect, RichText, TextureHandle, Vec2,
};
use script::Step;
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use theme::Theme;

const CREATOR: bool = cfg!(feature = "creator");
const TITLE: &str = if CREATOR { "创作者工作台" } else { "放学后的约定" };
const DEMO_SCRIPT: &str = "bg sunset\n这是一个后备示例：把 story.txt 放在程序同目录即可。\n";

struct App {
    home: home::Home,
    on_home: bool,
    script_text: String,
    saved_entry: Option<String>,
    script_error: String,
    script_warnings: Vec<String>,
    script: script::Script,
    theme: Theme,
    idx: usize,
    returns: Vec<usize>,
    entered_idx: Option<usize>,
    bg_editor: background::Editor,
    portraits: characters::Browser,
    background: String,
    prev_background: String,
    bg_changed_at: f64,
    chars: BTreeMap<String, CharState>,
    values: BTreeMap<values::Key, i32>,
    changes: (f64, Vec<String>),
    reactions: reactions::Reactions,
    show_values: bool,
    value_editor: Option<values::Editor>,
    backlog: Vec<(String, String)>,
    history_steps: rewind::History,
    voice: voice::Voice,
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
    notice: Option<(String, f64)>,
    tab: Tab,
    show_menu: bool,
    confirm_restart: bool,
    masks: HashMap<String, Vec<bool>>,
    prefetch: images::Prefetch,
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
                return Self::from_package(&dir);
            }
        }
        let arg = std::env::args().nth(1);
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
                Err(e) => (t, e, script::parse_script(DEMO_SCRIPT).unwrap()),
            },
            Err(_) => (
                DEMO_SCRIPT.to_string(),
                format!("找不到剧本 {:?}，已加载后备示例", story_path),
                script::parse_script(DEMO_SCRIPT).unwrap(),
            ),
        };
        let mut app = Self::from_script(story_path, theme_path, theme, script_text, script_error, script);
        app.saved_entry = saved_entry;
        app.home = home::Home::load(&app.theme_path);
        app.script_warnings = app.home.lint(&app.script);
        app.on_home = !CREATOR;
        if !CREATOR && !app.script_error.is_empty() {
            app.script = script::parse_script("故事加载失败，请检查游戏文件是否完整。").unwrap();
        }
        app
    }

    fn from_package(dir: &std::path::Path) -> Self {
        let mut package = package::Package::open(&dir.join("game.pak"));
        let text = package.as_mut().and_then(|pak| pak.text("story.txt")).unwrap_or_default();
        let theme = package.as_mut().and_then(|pak| pak.text("theme.toml"))
            .map(|s| Theme::from_text(&s)).unwrap_or_default();
        let config = package.as_mut().and_then(|pak| pak.text("values.ini")).unwrap_or_default();
        let script = script::parse_script(&text).and_then(|mut s| {
            s.config = values::Config::parse(config)?;
            Ok(s)
        }).ok().filter(|s| !s.steps.is_empty())
            .unwrap_or_else(|| script::parse_script("游戏资源加载失败。").unwrap());
        let mut app = Self::from_script(dir.join("story.txt"), dir.join("theme.toml"), theme, text, String::new(), script);
        app.home = home::Home::from_text(package.as_mut().and_then(|p| p.text("home.ini")).unwrap_or_default());
        app.on_home = true;
        app.package = package;
        app
    }

    fn from_script(story_path: PathBuf, theme_path: PathBuf, theme: Theme,
                   script_text: String, script_error: String, script: script::Script) -> Self {
        let script_warnings = script.lint();
        App {
            home: Default::default(),
            on_home: false,
            saved_entry: Some(script_text.clone()),
            script_text,
            script_error,
            script_warnings,
            values: script.config.initial(),
            script,
            theme,
            idx: 0,
            returns: Vec::new(),
            entered_idx: None,
            bg_editor: Default::default(),
            portraits: Default::default(),
            background: "sunset".into(),
            prev_background: "sunset".into(),
            bg_changed_at: -10.0,
            chars: BTreeMap::new(),
            changes: Default::default(),
            reactions: Default::default(),
            show_values: false,
            value_editor: None,
            backlog: Vec::new(),
            history_steps: Default::default(),
            voice: Default::default(),
            revealed: 0.0,
            last_time: 0.0,
            auto: false,
            auto_timer: 0.0,
            skip: false,
            package: None,
            music: music::Music::new(theme_path.with_file_name("assets/music")),
            show_editor: CREATOR,
            show_backlog: false,
            status: String::new(),
            notice: None,
            tab: Tab::Story,
            show_menu: false,
            confirm_restart: false,
            masks: HashMap::new(),
            prefetch: Default::default(),
            textures: HashMap::new(),
            story_path,
            theme_path,
        }
    }

    fn current_text(&self) -> Option<(Option<&str>, &str)> {
        match self.script.steps.get(self.idx) {
            Some(Step::Say { speaker, text }) => Some((Some(speaker), text)),
            Some(Step::Narrate(t)) => Some((None, t)),
            _ => None,
        }
    }
    fn current_choice(&self) -> Option<&[(String, String)]> {
        match self.script.steps.get(self.idx) {
            Some(Step::Choice(o)) => Some(o),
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

    fn apply_until_text(&mut self, now: f64) {
        if self.entered_idx == Some(self.idx) { return; }
        if self.current_choice().is_some() {
            self.skip = false;
            self.auto_timer = 0.;
            return;
        }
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
                    if let Some(c) = self.actor_mut(&id) { c.expr = expr; }
                    self.idx += 1;
                }
                Step::Move(id, pos) => {
                    let animated = self.theme.animations;
                    if let Some(c) = self.actor_mut(&id) { c.move_to(pos, now, animated); }
                    self.idx += 1;
                }
                Step::Shake(id, effect) => {
                    let enabled = self.theme.animations && !self.skip;
                    if let Some(c) = self.actor_mut(&id) {
                        c.shake = effect.filter(|_| enabled).map(|kind| (kind, now));
                    }
                    self.idx += 1;
                }
                Step::Mirror(id, on) => {
                    if let Some(c) = self.actor_mut(&id) { c.mirrored = on; }
                    self.idx += 1;
                }
                Step::Touch(id, on) => {
                    if let Some(c) = self.actor_mut(&id) { c.touch = on; }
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
                        .entry(id)
                        .and_modify(|c| {
                            c.expr = expr.clone();
                            c.move_to(pos.clone(), now, false);
                        })
                        .or_insert_with(|| CharState::new(expr, pos, now));
                    self.idx += 1;
                }
                Step::HideChar(id) => {
                    self.chars.remove(&id);
                    self.idx += 1;
                }
                Step::Label(label) => self.idx = self.run_rules(&label, now).unwrap_or(self.idx + 1),
                Step::Jump(target) => {
                    if let Some(&p) = self.script.labels.get(&target) {
                        self.idx = p;
                    } else {
                        self.idx = self.script.steps.len();
                    }
                }
                Step::Fav { id, amount, is_set } => {
                    self.change_value((id, values::FAV.into()), amount, is_set, now);
                    self.idx += 1;
                }
                Step::IfFav { id, op, value, target } => {
                    let v = *self.values.get(&(id, values::FAV.into())).unwrap_or(&0);
                    if values::compare(v, &op, value) {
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
        self.remember();
        self.voice.invalidate();
        self.entered_idx = None;
        self.auto_timer = 0.0;
        self.idx += 1;
        self.apply_until_text(now);
    }

    fn choose(&mut self, target: &str, now: f64) {
        let title = self.current_choice().unwrap_or_default().iter()
            .find(|(_, label)| label == target).map(|(title, _)| title.clone())
            .unwrap_or_else(|| target.to_owned());
        if let Some(&p) = self.script.labels.get(target) {
            self.remember();
            self.voice.invalidate();
            self.idx = p;
            self.skip = false;
            self.entered_idx = None;
            self.backlog.push((String::new(), format!("选择了「{}」", title)));
            self.apply_until_text(now);
        }
    }

    fn restart(&mut self, now: f64) {
        self.start_at(0, now);
    }

    fn start_at(&mut self, index: usize, now: f64) {
        self.reset_reading();
        self.auto = false;
        self.skip = false;
        self.auto_timer = 0.0;
        self.idx = index;
        self.entered_idx = None;
        self.bg_editor = Default::default();
        self.returns.clear();
        self.chars.clear();
        self.values = self.script.config.initial();
        self.changes = Default::default();
        self.reactions = Default::default();
        self.backlog.clear();
        self.background = "sunset".into();
        self.prev_background = "sunset".into();
        self.bg_changed_at = now;
        self.apply_until_text(now);
    }

    // 外部修改与未保存的编辑发生冲突时，保留两份。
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
                self.script_warnings = self.home.lint(&s);
                self.script = s;
                if !self.value_editor.as_ref().is_some_and(values::Editor::dirty) {
                    self.value_editor = None;
                }
                self.script_error.clear();
                self.textures.clear();
                self.prefetch.invalidate();
                self.masks.clear();
                self.portraits = Default::default();
                self.restart(now);
                self.status = if self.script_warnings.is_empty() {
                    "剧本已重载，条规检查通过".into()
                } else {
                    format!("剧本已重载，{} 条条规提醒见编辑器", self.script_warnings.len())
                };
            }
            Err(e) => self.script_error = e,
        }
    }

    fn save_path(&self) -> PathBuf {
        if CREATOR && self.package.is_none() {
            return self.story_path.with_file_name("save1.txt");
        }
        self.theme_path.with_file_name("assets").join("save1.txt")
    }

    fn save_game(&mut self) {
        let mut s = format!("idx={}\nbackground={}\n", self.idx, self.background);
        if let Some(i) = self.bg_editor.step {
            s.push_str(&format!("bg_step={i}\n"));
        }
        for addr in &self.returns {
            s.push_str(&format!("return={}\n", addr));
        }
        for (id, c) in &self.chars {
            s.push_str(&format!("char {} {} {} {} {}\n", id, c.expr, c.pos, c.mirrored as u8, c.touch as u8));
        }
        for ((id, name), value) in &self.values {
            s.push_str(&format!("value {id} {name} {value}\n"));
        }
        let p = self.save_path();
        let result = std::fs::create_dir_all(p.parent().unwrap()).and_then(|_| std::fs::write(&p, s));
        match result {
            Ok(_) => self.status = "已存档".into(),
            Err(e) => self.status = format!("存档失败：{}", e),
        }
    }

    fn load_game(&mut self, now: f64) {
        let mut result = std::fs::read_to_string(self.save_path());
        for name in ["save1.txt", "save.txt"] {
            if !result.as_ref().is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound) { break; }
            result = std::fs::read_to_string(self.story_path.with_file_name(name));
        }
        let text = match result {
            Ok(text) => text,
            Err(e) => {
                self.status = if e.kind() == std::io::ErrorKind::NotFound { "还没有存档".into() }
                    else { format!("读档失败：{e}") };
                return;
            }
        };
        let Some(idx) = text.lines().find_map(|line| line.strip_prefix("idx="))
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|&idx| idx <= self.script.steps.len()) else {
            self.status = "存档无效，已保留当前进度".into();
            return;
        };
        self.reset_reading();
        self.idx = idx;
        self.auto = false;
        self.skip = false;
        self.auto_timer = 0.0;
        self.bg_editor = Default::default();
        self.returns.clear();
        self.chars.clear();
        self.values = self.script.config.initial();
        self.changes = Default::default();
        self.reactions = Default::default();
        self.backlog.clear();
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("bg_step=") {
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
            } else if line.starts_with("fav ") || line.starts_with("value ") {
                let mut it = line.split_whitespace();
                let legacy = it.next() == Some("fav");
                let Some(id) = it.next() else { continue };
                let name = if legacy { values::FAV } else { it.next().unwrap_or("") };
                let key = (id.to_owned(), name.to_owned());
                if !self.script.config.accepts(&key) { continue; }
                let spec = self.script.config.spec(&key);
                if let Some(n) = it.next().and_then(|s| s.parse::<i32>().ok()) {
                    self.values.insert(key, n.clamp(spec.min, spec.max));
                }
            } else if let Some(rest) = line.strip_prefix("char ") {
                let mut it = rest.split_whitespace();
                if let Some(id) = it.next() {
                    self.chars.insert(
                        id.to_string(),
                        CharState::from_save(it, now),
                    );
                }
            }
        }
        self.entered_idx = None;
        self.revealed = 0.0;
        self.apply_until_text(now);
        if let Some((_, t)) = self.current_text() {
            self.revealed = t.chars().count() as f32;
        }
        self.status = "已载入存档".into();
    }

    fn find_char_texture(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        expr: &str,
    ) -> Option<(String, TextureHandle, [usize; 2])> {
        let names = std::iter::once(format!("assets/chars/{id}_{expr}.png"))
            .chain(["png", "jpg", "jpeg", "webp"].into_iter().map(|e| format!("assets/chars/{id}.{e}")))
            .chain(std::iter::once_with(|| format!("assets/chars/{id}_normal.png")));
        for c in names {
            if let Some((handle, size)) = self.get_texture(ctx, &c) {
                return Some((c, handle, size));
            }
        }
        None
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.render(ctx);
    }
}

impl App {
    fn render(&mut self, ctx: &egui::Context) {
        self.prepare_images(ctx);
        if self.on_home { self.schedule_images(ctx); }
        self.render_scene(ctx);
        self.sync_voice(ctx);
        if !self.on_home { self.schedule_images(ctx); }
    }

    fn render_scene(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        let dt = ((now - self.last_time).clamp(0.0, 0.1)) as f32;
        self.last_time = now;

        if self.on_home {
            self.home_screen(ctx, now);
            return;
        }

        self.apply_until_text(now);

        let speed = self.theme.typewriter_speed;
        if speed <= 0.0 {
            self.revealed = f32::MAX;
        } else if !self.fully_revealed() {
            self.revealed += dt * speed;
            let next_letter = (1. - self.revealed.fract()) / speed;
            ctx.request_repaint_after(std::time::Duration::from_secs_f32(next_letter.clamp(0.001, 0.08)));
        }
        if self.is_end() {
            self.skip = false;
            self.auto = false;
        }
        if self.auto && !self.voice.busy() && !self.overlay_open() && !self.show_editor && !self.is_end() && self.current_choice().is_none() && self.fully_revealed() {
            ctx.request_repaint_after(std::time::Duration::from_millis(80));
            self.auto_timer += dt;
            if self.auto_timer > 1.1 {
                self.advance(now);
                ctx.request_repaint();
            }
        }
        if self.skip && !self.overlay_open() && !self.show_editor && !self.is_end() && self.current_choice().is_none() {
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

        let reading = !self.overlay_open() && !self.show_editor && self.current_text().is_some();
        if !ctx.wants_keyboard_input() {
            if !self.overlay_open() && ctx.input(|i| i.key_pressed(egui::Key::Backspace)) {
                self.back();
            }
            if !self.overlay_open() && ctx.input(|i| i.key_pressed(egui::Key::T)) {
                self.toggle_voice();
            }
            if ctx.input(|i| i.key_pressed(egui::Key::V)) && !self.values.is_empty() {
                let open = !self.show_values;
                self.close_overlay();
                self.show_values = open;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::M)) { self.songs(); }
            if ctx.input(|i| i.key_pressed(egui::Key::B)) { self.history(); }
            if !self.overlay_open() && ctx.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter)) {
                self.advance(now);
            }
        }
        if CREATOR && ctx.input(|i| i.key_pressed(egui::Key::F1)) {
            self.show_editor = !self.show_editor;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if self.overlay_open() { self.close_overlay(); }
            else if self.show_editor { self.show_editor = false; }
            else { self.show_menu = true; }
        }
        self.studio(ctx, now);
        if !self.show_editor || !matches!(self.tab, Tab::Background | Tab::Home) {
            self.bg_editor.close();
        } else if self.tab == Tab::Home {
            self.bg_editor.preview = None;
        }
        let stage_rect = ctx.available_rect();
        if self.show_editor && self.tab == Tab::Home {
            self.close_overlay();
            self.home_screen(ctx, now);
            self.notice(ctx, now, stage_rect);
            return;
        }
        let tools = self.controls(ctx, stage_rect);
        if reading && !self.overlay_open() && !self.show_editor
            && ctx.input(|i| i.pointer.primary_clicked() && i.pointer.interact_pos()
                .is_some_and(|p| stage_rect.contains(p) && !tools.contains(p))) {
            self.advance(now);
        }
        egui::CentralPanel::default()
            .frame(egui::Frame { fill: Color32::BLACK, ..Default::default() })
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter_at(rect);

                let fade = if self.theme.animations && self.prev_background != self.background && self.bg_editor.preview.is_none() {
                    ((now - self.bg_changed_at) / 0.6).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                let cur_name = self.bg_editor.preview.clone().unwrap_or_else(|| self.background.clone());
                if fade < 1.0 {
                    let prev_name = self.prev_background.clone();
                    let prev_tex = self.find_named_bg_texture(ctx, &prev_name);
                    draw_background(&painter, rect, &prev_name, prev_tex, 1.0);
                }
                let cur_tex = self.find_named_bg_texture(ctx, &cur_name);
                draw_background(&painter, rect, &cur_name, cur_tex, fade);

                if self.theme.dim_bg > 0.01 {
                    let a = (self.theme.dim_bg * 255.0) as u8;
                    painter.rect_filled(rect, Rounding::ZERO, Color32::from_black_alpha(a));
                }

                if self.theme.show_petals {
                    draw_petals(&painter, rect, now);
                }

                self.draw_cast(&painter, rect, tools, now);

                self.draw_reactions(&painter, rect, tools, now);

                if self.theme.animations && (fade < 1.0 || self.theme.show_petals) {
                    ctx.request_repaint_after(std::time::Duration::from_millis(16));
                }
            });

        if let Some(options) = self.current_choice().filter(|_| !self.overlay_open()) {
            let radius = self.theme.corner_radius;
            let fill = self.theme.textbox_fill();
            let mut chosen = None;
            if !self.show_editor && !ctx.wants_keyboard_input() {
                use egui::Key::*;
                let keys = [Num1, Num2, Num3, Num4, Num5, Num6, Num7, Num8, Num9];
                chosen = ctx.input(|i| i.events.iter().find_map(|event| {
                    if let egui::Event::Key { key, pressed: true, repeat: false, modifiers, .. } = event {
                        if modifiers.is_none() {
                            let index = keys.iter().position(|k| k == key)?;
                            return options.get(index).map(|(_, target)| target.clone());
                        }
                    }
                    None
                }));
            }
            Area::new(Id::new("choices"))
                .anchor(Align2::CENTER_CENTER, stage_rect.center() - ctx.screen_rect().center())
                .show(ctx, |ui| {
                    egui::Frame {
                        inner_margin: egui::Margin::same(18.0),
                        ..Default::default()
                    }
                    .show(ui, |ui| {
                        ui.vertical_centered(|ui| {
                            for (text, target) in options {
                                let btn = egui::Button::new(
                                    RichText::new(text).size(self.theme.choice_size).color(self.theme.foreground()),
                                )
                                .fill(fill)
                                .rounding(Rounding::same(radius))
                                .min_size(Vec2::new((stage_rect.width()-60.).min(380.0), 54.0));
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

        if !self.is_end() && self.current_choice().is_none() {
            if let Some((speaker, full_text)) = self.current_text() {
                let end = full_text.char_indices().nth(self.revealed as usize)
                    .map_or(full_text.len(), |(byte, _)| byte);
                let shown = &full_text[..end];
                let accent = self.theme.accent;
                let th = self.theme.clone();
                let stage = stage_rect;
                let width = (stage.width() - th.textbox_margin * 2.0).clamp(100., 1280.);
                let pad = (width * 0.036).clamp(20., 42.);
                let name_h = if speaker.is_some() { th.name_size + 16. } else { 0. };
                let top = ((th.textbox_height - name_h - th.text_size * 1.4) * 0.40).clamp(12., 44.);
                Area::new(Id::new("textbox"))
                    .interactable(false)
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(stage.center().x - ctx.screen_rect().center().x, -th.textbox_margin))
                    .show(ctx, |ui| {
                        ui.set_width(width);
                        ui.set_height(th.textbox_height);
                        egui::Frame {
                            fill: th.textbox_fill(),
                            rounding: Rounding::same(th.corner_radius),
                            inner_margin: egui::Margin { left: pad, right: pad + 12., top, bottom: 18. },
                            ..Default::default()
                        }
                        .show(ui, |ui| {
                            ui.set_min_size(Vec2::new(width - 2. * pad - 12., th.textbox_height - top - 18.));
                            if let Some(name) = &speaker {
                                let (display, color) = self.script.speaker(name, accent);
                                ui.label(
                                    RichText::new(display).strong().size(th.name_size).color(color),
                                );
                                ui.add_space(6.0);
                            }
                            ui.label(
                                RichText::new(shown).size(th.text_size).color(th.foreground()),
                            );
                            if th.show_indicator && self.fully_revealed() {
                                let tip = ui.min_rect().right_bottom() + Vec2::new(12., -8.);
                                let stroke = egui::Stroke::new(2.0_f32, accent);
                                ui.painter().line_segment([tip - Vec2::new(7., 6.), tip], stroke);
                                ui.painter().line_segment([tip + Vec2::new(7., -6.), tip], stroke);
                            }
                        });
                    });
            }
        }

        if self.is_end() && !self.overlay_open() {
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
                            ui.label(RichText::new("全剧终").size(30.0).strong().color(self.theme.foreground()));
                            ui.add_space(10.0);
                            if ui
                                .add(
                                    egui::Button::new(RichText::new("再读一次").size(18.0).color(Color32::from_rgb(39,31,44)))
                                        .fill(accent)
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

        self.game_menu(ctx, stage_rect, now);
        self.values_window(ctx);
        self.music.update(ctx);
        self.notice(ctx, now, stage_rect);

        if self.show_backlog {
            let mut visible = true;
            egui::Window::new("剧情回顾")
                .open(&mut visible).collapsible(false)
                .default_width(540.0)
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
                .default_height(360.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().stick_to_bottom(true).show(ui, |ui| {
                        for (who, text) in &self.backlog {
                            ui.horizontal_wrapped(|ui| {
                                if !who.is_empty() {
                                    let (name, color) = self.script.speaker(who, self.theme.accent);
                                    ui.label(RichText::new(name).strong().color(color));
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
            self.show_backlog = visible;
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
    if let Some((handle, [w, h])) = tex {
        let ratio = rect.aspect_ratio() * h as f32 / w as f32;
        let size = Vec2::new(ratio.min(1.), ratio.recip().min(1.));
        painter.image(
            handle.id(),
            rect,
            Rect::from_center_size(Pos2::new(0.5, 0.5), size),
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

// 用原表情检测触碰，避免换图后反复触发。
fn sprite_hit(r: Rect, [w, h]: [usize; 2], mask: &[bool], p: Pos2, mirrored: bool) -> bool {
    if !r.contains(p) { return false; }
    let x = ((p.x - r.left()) / r.width() * w as f32) as usize;
    let y = ((p.y - r.top()) / r.height() * h as f32) as usize;
    if x >= w || y >= h { return false; }
    let x = if mirrored { w - 1 - x } else { x };
    mask.get(y * w + x).copied().unwrap_or(false)
}

fn draw_placeholder(
    painter: &egui::Painter, id: &str, c: &CharState, cx: f32, bottom_y: f32,
    span_h: f32, enter: f32, dim: f32,
) {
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
        Pos2::new(cx, bottom_y - body_h / 2.0),
        Vec2::new(120.0, body_h),
    );
    painter.rect_filled(body_r, Rounding::same(16.0), body);
    let head_c = Pos2::new(cx, bottom_y - body_h - 58.0);
    painter.circle_filled(head_c, 54.0, skin);
    painter.circle_filled(Pos2::new(head_c.x, head_c.y - 16.0), 56.0, dark);
    painter.circle_filled(Pos2::new(head_c.x, head_c.y + 4.0), 50.0, skin);
    painter.text(
        Pos2::new(head_c.x, head_c.y + 8.0),
        Align2::CENTER_CENTER,
        expr_face(&c.expr),
        FontId::proportional(24.0),
        Color32::from_rgba_unmultiplied(70, 50, 60, (enter * 255.0 * dim) as u8),
    );
    let name_r = Rect::from_center_size(Pos2::new(cx, bottom_y + 18.0), Vec2::new(120.0, 28.0));
    painter.rect_filled(name_r, Rounding::same(14.0), Color32::from_rgba_unmultiplied(20, 16, 28, (enter * 210.0) as u8));
    painter.text(
        Pos2::new(cx, bottom_y + 19.0),
        Align2::CENTER_CENTER,
        id,
        FontId::proportional(16.0),
        Color32::WHITE,
    );
}

fn configure_style(ctx: &egui::Context) {
    load_system_cjk_font(ctx);
    ctx.style_mut(|style| {
        style.spacing.button_padding = Vec2::new(10., 6.);
        style.spacing.item_spacing = Vec2::new(8., 7.);
        style.spacing.window_margin = egui::Margin::same(16.);
        style.visuals.window_fill = Color32::from_rgb(38, 31, 43);
        style.visuals.panel_fill = Color32::from_rgb(32, 27, 38);
        style.visuals.window_rounding = Rounding::same(14.);
        style.visuals.selection.bg_fill = Color32::from_rgb(118, 68, 80);
        style.visuals.widgets.noninteractive.fg_stroke.color = Color32::from_rgb(231, 220, 226);
        style.visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(251, 241, 238);
        style.visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(69, 53, 67);
        style.visuals.widgets.hovered.bg_fill = Color32::from_rgb(101, 69, 82);
        style.visuals.widgets.hovered.weak_bg_fill = Color32::from_rgb(101, 69, 82);
        for key in [egui::TextStyle::Button, egui::TextStyle::Body, egui::TextStyle::Monospace] {
            if let Some(font) = style.text_styles.get_mut(&key) { font.size = 15.; }
        }
    });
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

const NEW_GAME_STORY: &str = include_str!("../templates/story.txt");

fn scaffold_new_game(dir: &std::path::Path) -> Result<(), String> {
    let story = dir.join("story.txt");
    if story.exists() {
        return Err(format!("{} 已经有 story.txt，不覆盖（换个文件夹名）", dir.display()));
    }
    for (folder, hint) in [
        ("assets", "背景图放 bg，人物透明 PNG 放 chars。"),
        ("assets/music", include_str!("../assets/music/README.md")),
        ("assets/voice", include_str!("../assets/voice/README.md")),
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
    if !dir.join("home.ini").exists() {
        std::fs::write(dir.join("home.ini"), include_str!("../templates/home.ini")).map_err(|e| e.to_string())?;
    }
    if !dir.join("values.ini").exists() {
        std::fs::write(dir.join("values.ini"), include_str!("../templates/values.ini")).map_err(|e| e.to_string())?;
    }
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
    let args = if !CREATOR && std::env::current_exe().is_ok_and(|p| p.with_file_name("game.pak").exists()) {
        Vec::new()
    } else { args };
    if let Some(pos) = args.iter().position(|a| a == "--new") {
        let Some(name) = args.get(pos + 1) else {
            eprintln!("用法：rust-galgame-engine.exe --new <文件夹名>");
            std::process::exit(2);
        };
        match scaffold_new_game(std::path::Path::new(name)) {
            Ok(()) => {
                println!("已新建游戏骨架：{}", name);
                println!("运行 .\\creator.exe \"{}/story.txt\" 开始创作。", name);
                return Ok(());
            }
            Err(e) => {
                eprintln!("新建失败：{}", e);
                std::process::exit(2);
            }
        }
    }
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
                    let warns = home::Home::load(std::path::Path::new(&path)).lint(&s);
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
            configure_style(&cc.egui_ctx);
            let app = App::new(cc);
            if !CREATOR {
                let title = app.home.window_title();
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.into()));
            }
            Ok(Box::new(app))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn game(src: &str) -> App {
        let path = PathBuf::from("story.txt");
        let script = if src == include_str!("../story.txt") {
            script::parse_project(&path, src).unwrap()
        } else { script::parse_script(src).unwrap() };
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
            assert_eq!(app.values.get(&("yuki".into(), values::FAV.into())).copied().unwrap_or(0), if route == "classroom" { 0 } else { 5 });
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
        app.theme_path = dir.join("theme.toml");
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
        std::fs::write(app.save_path(), "idx=999999\n").unwrap();
        app.load_game(0.);
        assert!(app.status.contains("存档无效"));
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
        let hit = |x, y| sprite_hit(r, [2, 2], &[false, true, true, false], Pos2::new(x, y), false);
        assert!(sprite_hit(r, [2, 2], &[false, true, true, false], Pos2::new(15., 25.), true));
        assert!(!hit(15., 25.) && hit(90., 25.) && !hit(110., 20.) && !hit(9., 20.));
    }

    #[test]
    fn role_and_stage_directions_survive_save() {
        let mut app = game("role yuki 小雪 #ffbb88\nchar yuki normal left\n开场\nmove yuki right\nmirror yuki on\ntouch yuki off\nyuki[shy]：你好\nhide yuki\n再见");
        assert_eq!(app.script.speaker("Yuki", Color32::WHITE), ("小雪", Color32::from_rgb(255,187,136)));
        next(&mut app);
        let c = &app.chars["yuki"];
        assert_eq!(c.expr, "shy");
        assert!((c.position(1.175, true) - 0.5).abs() < 0.001);
        assert_eq!(c.position(1., false), 0.74);
        assert_eq!(app.backlog.last().unwrap().1, "你好");
        let dir = PathBuf::from(format!("target/test-role-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        app.story_path = dir.join("story.txt");
        app.theme_path = dir.join("theme.toml");
        app.save_game();
        next(&mut app);
        assert!(app.chars.is_empty());
        app.load_game(5.);
        let c = &app.chars["yuki"];
        assert!(c.mirrored && !c.touch && c.pos == "right" && c.expr == "shy");
        assert!(c.sprite_uv().min.x > c.sprite_uv().max.x);
        let old = CharState::from_save("normal center".split_whitespace(), 0.);
        assert!(old.touch && !old.mirrored);
        app.restart(6.);
        assert!(app.chars["yuki"].touch && !app.chars["yuki"].mirrored);
    }

    #[test]
    fn invalid_stage_directions_report_the_line() {
        for line in ["role yuki", "role yuki 小雪 #123", "mirror yuki yes",
                     "move yuki up", "touch yuki", "yuki[]: hi", "role Yuki 雪",
                     "shake yuki", "shake yuki fast", "shake yuki shy extra"] {
            let err = script::parse_script(&format!("role yuki 小雪\n{line}")).err().unwrap();
            assert!(err.starts_with("第2行"), "{err}");
        }
    }
}
