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
    script_error: String,
    script_warnings: Vec<String>,
    script: script::Script,
    theme: Theme,
    // 运行时状态
    idx: usize,
    entered_idx: Option<usize>,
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
    show_editor: bool,
    show_backlog: bool,
    status: String,
    textures: HashMap<String, Option<(TextureHandle, [usize; 2])>>,
    story_path: PathBuf,
    theme_path: PathBuf,
}

impl App {
    fn new(_cc: &eframe::CreationContext<'_>) -> Self {
        let root = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        let arg = std::env::args().nth(1);
        let story_path = match &arg {
            Some(p) if !p.starts_with('-') => {
                let p = PathBuf::from(p);
                if p.is_absolute() { p } else { root.join(p) }
            }
            _ => root.join("story.txt"),
        };
        let theme_path = root.join("theme.toml");
        let theme = Theme::load(&theme_path);
        let (script_text, script_error, script) = match std::fs::read_to_string(&story_path) {
            Ok(t) => match script::parse_script(&t) {
                Ok(s) => (t, String::new(), s),
                Err(e) => (t.clone(), e, script::parse_script(DEMO_SCRIPT).unwrap()),
            },
            Err(_) => (
                DEMO_SCRIPT.to_string(),
                format!("找不到剧本 {:?}，已加载后备示例", story_path),
                script::parse_script(DEMO_SCRIPT).unwrap(),
            ),
        };
        let script_warnings = script.lint();
        App {
            script_text,
            script_error,
            script_warnings,
            script,
            theme,
            idx: 0,
            entered_idx: None,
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
            show_editor: false,
            show_backlog: false,
            status: "★ 就绪：空格/点击 推进 · F1 UI编辑器 · B 回顾".into(),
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
        loop {
            let Some(step) = self.script.steps.get(self.idx).cloned() else { break };
            match step {
                Step::Background(name) => {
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
                    let new = if is_set { amount } else { old + amount }.clamp(0, 100);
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
                Step::Choice(_) => break,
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
        if let Some(&p) = self.script.labels.get(target) {
            self.idx = p;
            self.entered_idx = None;
            self.backlog.push((String::new(), format!("★ 选择：{}", target)));
            self.apply_until_text(now);
        }
    }

    fn restart(&mut self, now: f64) {
        self.idx = 0;
        self.entered_idx = None;
        self.chars.clear();
        self.favs.clear();
        self.fav_popup = None;
        self.backlog.clear();
        self.background = "sunset".into();
        self.prev_background = "sunset".into();
        self.bg_changed_at = now;
        self.apply_until_text(now);
    }

    fn reload_script_from_text(&mut self, now: f64) {
        match script::parse_script(&self.script_text) {
            Ok(s) => {
                self.script_warnings = s.lint();
                self.script = s;
                self.script_error.clear();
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
        self.chars.clear();
        self.favs.clear();
        self.fav_popup = None;
        self.backlog.clear();
        for line in text.lines() {
            if let Some(v) = line.strip_prefix("idx=") {
                self.idx = v.trim().parse().unwrap_or(0);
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
        let loaded = std::fs::File::open(key).ok().and_then(|f| {
            let img = image::ImageReader::new(std::io::BufReader::new(f))
                .with_guessed_format()
                .ok()?
                .decode()
                .ok()?;
            let rgba = img.to_rgba8();
            let (w, h) = (rgba.width() as usize, rgba.height() as usize);
            let color = egui::ColorImage::from_rgba_unmultiplied([w, h], rgba.as_raw());
            Some((ctx.load_texture(key, color, egui::TextureOptions::default()), [w, h]))
        });
        self.textures.insert(key.to_string(), loaded.clone());
        loaded
    }

    fn bg_texture_candidates(&self) -> Vec<String> {
        let name = &self.background;
        if name.contains('/') || name.contains('\\') || name.contains('.') {
            return vec![format!("assets/{}", name), name.clone()];
        }
        ["png", "jpg", "jpeg", "webp"]
            .iter()
            .map(|e| format!("assets/bg/{}.{}", name, e))
            .collect()
    }
    fn char_texture_candidates(&self, id: &str, expr: &str) -> Vec<String> {
        let mut v = vec![format!("assets/chars/{}_{}.png", id, expr)];
        for e in ["png", "jpg", "jpeg", "webp"] {
            v.push(format!("assets/chars/{}.{}", id, e));
        }
        v
    }
    fn find_bg_texture(&mut self, ctx: &egui::Context) -> Option<(TextureHandle, [usize; 2])> {
        for c in self.bg_texture_candidates() {
            if let Some(t) = self.get_texture(ctx, &c) {
                return Some(t);
            }
        }
        None
    }
    fn find_char_texture(
        &mut self,
        ctx: &egui::Context,
        id: &str,
        expr: &str,
    ) -> Option<(TextureHandle, [usize; 2])> {
        for c in self.char_texture_candidates(id, expr) {
            if let Some(t) = self.get_texture(ctx, &c) {
                return Some(t);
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
        if speed > 0.0 && !self.fully_revealed() {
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
        if self.auto && !self.is_end() && self.current_choice().is_none() && self.fully_revealed() {
            self.auto_timer += dt;
            if self.auto_timer > 1.1 {
                self.advance(now);
            }
        }
        if self.skip && !self.is_end() && self.current_choice().is_none() {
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
            if ctx.input(|i| i.key_pressed(egui::Key::Space) || i.key_pressed(egui::Key::Enter)) {
                self.advance(now);
            }
            if ctx.input(|i| i.key_pressed(egui::Key::F1)) {
                self.show_editor = !self.show_editor;
            }
            if ctx.input(|i| i.key_pressed(egui::Key::B)) {
                self.show_backlog = !self.show_backlog;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            self.show_editor = false;
            self.show_backlog = false;
        }
        // 点击空白推进（选项/面板打开时不推）
        if ctx.input(|i| i.pointer.primary_clicked())
            && !self.show_editor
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
                    ui.label(RichText::new("Rust Galgame Engine ★").strong().color(self.theme.accent).size(16.0));
                    if ui.button("回顾 B").clicked() { self.show_backlog = !self.show_backlog; }
                    if ui.button(if self.show_editor { "UI编辑器 开" } else { "UI编辑器 F1" }).clicked() {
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
        if self.show_editor {
            egui::SidePanel::right("editor")
                .default_width(340.0)
                .show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.heading("UI 模板编辑器 ★");
                        ui.label("拖动即时预览；满意后保存到 theme.toml");
                        ui.separator();
                        ui.label(RichText::new("一键预设").strong());
                        egui::Grid::new("presets").num_columns(3).show(ui, |ui| {
                            for (name, preset) in Theme::presets() {
                                if ui.button(name).clicked() {
                                    self.theme = preset;
                                    self.status = format!("★ 已应用预设：{}", name);
                                }
                                if name == "暗夜紫" || name == "奶油橘" {} // grid 自动换行占位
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
                        ui.label("改完点重载 = 立刻从头预览，不用重启游戏");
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
                            if ui.button("保存到 story.txt").clicked() {
                                match std::fs::write(&self.story_path, &self.script_text) {
                                    Ok(_) => self.status = "★ story.txt 已保存".into(),
                                    Err(e) => self.status = format!("保存失败：{}", e),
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

        // ---------- 主画面 ----------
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
                let cur_name = self.background.clone();
                if fade < 1.0 && prev_name != cur_name {
                    let prev_tex = self.find_named_bg_texture(ctx, &prev_name);
                    draw_background(&painter, rect, &prev_name, prev_tex, 1.0);
                }
                let cur_tex = self.find_bg_texture(ctx);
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
                for (id, c) in &char_list {
                    let speaking = speaker_lower
                        .as_ref()
                        .map(|s| s == &id.to_lowercase())
                        .unwrap_or(false);
                    let tex = self.find_char_texture(ctx, id, &c.expr);
                    draw_character(&painter, rect, bottom_y, id, c, speaking, tex, now, self.theme.animations);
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
        if let Some(options) = self.current_choice() {
            let radius = self.theme.corner_radius;
            let fill = self.theme.textbox_fill();
            let mut chosen: Option<String> = None;
            Area::new(Id::new("choices"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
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
                let screen_w = ctx.screen_rect().width();
                let editor_w: f32 = if self.show_editor { 340.0 } else { 0.0 };
                let width = (screen_w - editor_w - th.textbox_margin * 2.0).max(280.0);
                Area::new(Id::new("textbox"))
                    .anchor(Align2::CENTER_BOTTOM, Vec2::new(0.0, -th.textbox_margin))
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
        if self.is_end() {
            let accent = self.theme.accent;
            Area::new(Id::new("the_end"))
                .anchor(Align2::CENTER_CENTER, Vec2::ZERO)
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
        let candidates: Vec<String> =
            if name.contains('/') || name.contains('\\') || name.contains('.') {
                vec![format!("assets/{}", name), name.to_string()]
            } else {
                ["png", "jpg", "jpeg", "webp"].iter().map(|e| format!("assets/bg/{}.{}", name, e)).collect()
            };
        for c in candidates {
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

fn draw_character(
    painter: &egui::Painter,
    area: Rect,
    bottom_y: f32,
    id: &str,
    c: &CharState,
    speaking: bool,
    tex: Option<(TextureHandle, [usize; 2])>,
    now: f64,
    animations: bool,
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

    if let Some((handle, [w, h])) = tex {
        let slot_h = (span_h * 0.92).min(520.0);
        let aspect = h as f32 / (w as f32).max(1.0);
        let slot_w = slot_h / aspect.max(0.05);
        let r = Rect::from_center_size(
            Pos2::new(cx, bottom_y - slot_h / 2.0 + slide),
            Vec2::new(slot_w, slot_h),
        );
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
const NEW_GAME_STORY: &str = "\
# 新游戏剧本模板（条规见同目录或引擎 docs/RULES.md）
# 命名条规：label、角色 id、bg 名一律小写蛇形，如 heroine_a / route_a / sunset
bg sunset
char hero normal center

narrate 这里写故事开头，一句一行。
Hero: 你好，我是主角。把这行改成你的台词。

choice:
  - 走左边 -> route_left
  - 走右边 -> route_right

label route_left:
bg park
fav hero +2
Hero: 左边这条路，讲 A 分支的剧情……
jump ending

label route_right:
bg night
Hero: 右边这条路，讲 B 分支的剧情……
jump ending

label ending:
bg sunset
Hero: 两个分支最后汇到这里。继续往下写就好。
narrate —— 未完待续 ——
";

/// --new <文件夹>：建一个能直接跑的新游戏骨架，绝不覆盖已有 story.txt。
fn scaffold_new_game(dir: &std::path::Path) -> Result<(), String> {
    let story = dir.join("story.txt");
    if story.exists() {
        return Err(format!("{} 已经有 story.txt，不覆盖（换个文件夹名）", dir.display()));
    }
    std::fs::create_dir_all(dir.join("assets/bg")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir.join("assets/chars")).map_err(|e| e.to_string())?;
    std::fs::create_dir_all(dir.join("themes")).map_err(|e| e.to_string())?;
    std::fs::write(&story, NEW_GAME_STORY).map_err(|e| e.to_string())?;
    Theme::default().save(&dir.join("theme.toml")).map_err(|e| e.to_string())?;
    std::fs::write(
        dir.join("assets/README.md"),
        "素材放这里：bg/<背景名>.png、chars/<角色id>.png。命名小写蛇形，跟剧本对上即可。",
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    // 创作者工具：--new <文件夹> 建新游戏骨架并退出，不开窗口
    if let Some(pos) = args.iter().position(|a| a == "--new") {
        let Some(name) = args.get(pos + 1) else {
            eprintln!("用法：rust-galgame-engine.exe --new <文件夹名>");
            std::process::exit(2);
        };
        match scaffold_new_game(std::path::Path::new(name)) {
            Ok(()) => {
                println!("已新建游戏骨架：{}", name);
                println!("下一步：{}/rust-galgame-engine.exe 双击运行（或把 exe 拷进该文件夹再双击）", name);
                println!("改 {}/story.txt 写剧本，按 F1 用编辑器调 UI 并预览。", name);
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
            Ok(text) => match script::parse_script(&text) {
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
            .with_title("Rust Galgame Engine ★")
            .with_inner_size([1280.0, 760.0])
            .with_min_inner_size([800.0, 500.0]),
        ..Default::default()
    };
    eframe::run_native(
        "Rust Galgame Engine",
        options,
        Box::new(|cc| {
            load_system_cjk_font(&cc.egui_ctx);
            Ok(Box::new(App::new(cc)))
        }),
    )
}
