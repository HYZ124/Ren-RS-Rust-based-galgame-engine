use super::*;
use egui::{pos2, vec2, Sense, Stroke};
use std::path::Path;

#[derive(Clone, PartialEq)]
struct Settings {
    title: String,
    background: String,
    links: Vec<(String, String)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { title: String::new(), background: "sunset".into(), links: Vec::new() }
    }
}

#[derive(Default)]
pub(super) struct Home {
    settings: Settings,
    saved: Settings,
    source: String,
    error: String,
}

impl Home {
    pub fn background(&self) -> &str { &self.settings.background }

    pub fn window_title(&self) -> &str {
        let title = self.settings.title.trim();
        if title.is_empty() { "RenRS" } else { title }
    }

    pub fn load(theme: &Path) -> Self {
        match std::fs::read_to_string(theme.with_file_name("home.ini")) {
            Ok(text) => Self::from_text(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Self::default(),
            Err(e) => Self { error: format!("无法读取 home.ini：{e}"), ..Default::default() },
        }
    }

    pub fn from_text(source: String) -> Self {
        let mut settings = Settings::default();
        let mut error = String::new();
        for (i, line) in source.trim_start_matches('\u{feff}').lines().enumerate() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') { continue; }
            match line.split_once('=').map(|(k, v)| (k.trim(), v.trim())) {
                Some(("title", title)) => settings.title = title.into(),
                Some(("background", bg)) if !bg.is_empty() && !bg.contains(['/', '\\', ':']) =>
                    settings.background = bg.into(),
                Some(("button", entry)) if entry.contains("->") => {
                    let (name, label) = entry.split_once("->").unwrap();
                    settings.links.push((name.trim().into(), label.trim().into()));
                }
                _ => {
                    error = format!("请检查 home.ini 第 {} 行，修改文件后重新载入。", i + 1);
                    break;
                }
            }
        }
        Self { saved: settings.clone(), settings, source, error }
    }

    pub fn dirty(&self) -> bool { self.settings != self.saved }

    pub fn lint(&self, script: &script::Script) -> Vec<String> {
        let mut warnings = script.lint_with_entries(self.settings.links.iter().map(|(_, label)| label.as_str()));
        if let Err(e) = self.checked_text(script) { warnings.push(e); }
        warnings
    }

    pub fn checked_text(&self, script: &script::Script) -> Result<String, String> {
        if !self.error.is_empty() { return Err(self.error.clone()); }
        let s = &self.settings;
        if s.title.chars().count() > 32 { return Err("主页标题请控制在 32 个字以内。".into()); }
        let mut text = format!("title = {}\nbackground = {}\n", s.title.trim(), s.background);
        let mut used = std::collections::HashSet::from(["开始"]);
        for (name, target) in &s.links {
            let name = name.trim();
            if name.is_empty() || name.contains("->") || name.chars().count() > 10 || !used.insert(name) {
                return Err("主页按钮请用不重复的 1 至 10 个字，避开「开始」和 ->。".into());
            }
            if !script.labels.contains_key(target) {
                return Err(format!("主页「{name}」需要选择有效的剧情标签。"));
            }
            text.push_str(&format!("button = {name} -> {target}\n"));
        }
        Ok(text)
    }

    fn save(&mut self, theme: &Path, script: &script::Script) -> Result<(), String> {
        let text = self.checked_text(script)?;
        let disk = Self::load(theme);
        if !disk.error.is_empty() || disk.source != self.source {
            return Err("home.ini 在外部有改动，已保留磁盘内容。请先核对再重载。".into());
        }
        std::fs::write(theme.with_file_name("home.ini"), &text).map_err(|e| e.to_string())?;
        *self = Self::from_text(text);
        Ok(())
    }
}

impl App {
    pub(super) fn home_tab(&mut self, ui: &mut egui::Ui) {
        if self.bg_editor.files.is_none() { self.list_backgrounds(); }
        ui.label("游戏标题");
        ui.add(egui::TextEdit::singleline(&mut self.home.settings.title)
            .hint_text("留空可使用自带标题的背景图").desired_width(f32::INFINITY).char_limit(32));
        ui.horizontal(|ui| {
            ui.label("背景");
            egui::ComboBox::from_id_salt("home_bg").width(150.)
                .selected_text(&self.home.settings.background).show_ui(ui, |ui| {
                    let bg = &mut self.home.settings.background;
                    ui.selectable_value(bg, "sunset".into(), "sunset");
                    for file in self.bg_editor.files.iter().flatten() {
                        ui.selectable_value(bg, file.clone(), file);
                    }
                });
            if ui.button("刷新图片").clicked() { self.refresh_backgrounds(); }
        });
        ui.separator();
        ui.label("「开始」从第一行进入故事。");
        let mut labels: Vec<_> = self.script.labels.keys().collect();
        labels.sort_by_key(|name| self.script.labels[*name]);
        let mut remove = None;
        for (i, (name, label)) in self.home.settings.links.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(name).hint_text("按钮名").desired_width(100.).char_limit(10));
                egui::ComboBox::from_id_salt(("home_link", i)).width(122.)
                    .selected_text(if label.is_empty() { "选择标签" } else { label.as_str() })
                    .show_ui(ui, |ui| {
                        for &key in &labels { ui.selectable_value(label, key.clone(), key); }
                    });
                if ui.button("移除").clicked() { remove = Some(i); }
            });
        }
        if let Some(i) = remove { self.home.settings.links.remove(i); }
        if ui.button("＋ 添加按钮").clicked() {
            self.home.settings.links.push(Default::default());
        }
        ui.label("可选按钮直接进入对应标签。新增标签后请先重载剧本。");
        if let Err(e) = self.home.checked_text(&self.script) { ui.colored_label(Color32::LIGHT_RED, e); }
        ui.horizontal(|ui| {
            if ui.button("保存主页").clicked() {
                self.status = self.home.save(&self.theme_path, &self.script)
                    .map(|_| "主页已保存".into()).unwrap_or_else(|e| e);
                self.script_warnings = self.home.lint(&self.script);
            }
            if ui.button("放弃修改并重载").clicked() {
                self.home = Home::load(&self.theme_path);
                self.script_warnings = self.home.lint(&self.script);
            }
        });
        ui.label("点击左侧的按钮试读，按 F1 返回工作台。");
    }

    pub(super) fn home_screen(&mut self, ctx: &egui::Context, now: f64) {
        let bg = self.home.settings.background.clone();
        let tex = self.find_named_bg_texture(ctx, &bg);
        let s = &self.home.settings;
        let mut target = None;
        egui::CentralPanel::default().frame(egui::Frame::none()).show(ctx, |ui| {
            let r = ui.max_rect();
            let p = ui.painter_at(r);
            draw_background(&p, r, &bg, tex, 1.);
            let mut wash = egui::Mesh::default();
            for point in [r.left_top(), r.left_bottom(), r.right_top(), r.right_bottom()] {
                let opacity = if point.x == r.left() { 200 } else { 10 };
                wash.colored_vertex(point, Color32::from_rgba_unmultiplied(28, 16, 40, opacity));
            }
            wash.add_triangle(0, 1, 2);
            wash.add_triangle(1, 2, 3);
            p.add(wash);
            if self.theme.show_petals && self.theme.animations {
                draw_petals(&p, r, now);
                ctx.request_repaint_after(std::time::Duration::from_millis(16));
            }
            let scale = (r.height() / 760.).clamp(0.78, 1.4);
            let left = r.left() + r.width() * 0.105;
            let ink = Color32::from_rgb(255, 249, 239);
            let mut top = r.top() + r.height() * 0.42;
            if !s.title.trim().is_empty() {
                let title = s.title.trim();
                let font = (68. * scale).min(r.width() * 0.79 / title.chars().count() as f32).max(17.);
                let galley = p.layout(title.into(), FontId::proportional(font), ink, r.width() * 0.81);
                let at = pos2(left, top - galley.size().y * 0.65);
                p.galley(at, galley.clone(), ink);
                top = at.y + galley.size().y + 22. * scale;
                p.line_segment([pos2(left, top), pos2(left + 74. * scale, top)], Stroke::new(3_f32, self.theme.accent));
                top += 42. * scale;
            }
            let width = 240. * scale;
            let panel = Rect::from_min_max(pos2(left, top), pos2(left + width + 16., r.bottom() - 18.));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(panel), |ui| {
                egui::ScrollArea::vertical().id_salt("home_buttons").show(ui, |ui| {
                    let mut button = |label: &str, index: usize, primary: bool| {
                        let (bounds, response) = ui.allocate_exact_size(vec2(width, 54. * scale), Sense::click());
                        let p = ui.painter();
                        let hover = response.hovered() || response.has_focus();
                        let fill = if hover { self.theme.accent } else if primary { ink }
                            else { Color32::from_black_alpha(140) };
                        let fg = if hover || primary { Color32::from_rgb(52, 33, 45) } else { ink };
                        p.rect_filled(bounds, bounds.height() / 2., fill);
                        let size = (21. * scale).min((width - 65. * scale) / label.chars().count().max(1) as f32);
                        p.text(bounds.left_center() + vec2(28. * scale, 0.), Align2::LEFT_CENTER,
                            label, FontId::proportional(size), fg);
                        let tip = bounds.right_center() - vec2(if hover { 22. } else { 28. }, 0.) * scale;
                        p.line_segment([tip - vec2(6., 6.), tip], Stroke::new(2_f32, fg));
                        p.line_segment([tip - vec2(6., -6.), tip], Stroke::new(2_f32, fg));
                        if response.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() { target = Some(index); }
                    };
                    button("开始", 0, true);
                    for (name, label) in &s.links {
                        if let Some(&index) = self.script.labels.get(label) {
                            if !name.trim().is_empty() { button(name.trim(), index, false); }
                        }
                    }
                });
            });
        });
        if self.on_home && ctx.input(|i| i.key_pressed(egui::Key::Enter)) && target.is_none() {
            target = Some(0);
        }
        if let Some(index) = target {
            self.on_home = false;
            self.show_editor = false;
            self.tab = Tab::Story;
            self.close_overlay();
            self.start_at(index, now);
            ctx.request_repaint();
        }
    }
}
