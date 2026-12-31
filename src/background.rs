use super::{App, egui};
use std::path::{Path, PathBuf};

const FORMATS: [&str; 4] = ["png", "jpg", "jpeg", "webp"];

fn is_image(name: &str) -> bool {
    name.rsplit_once('.').is_some_and(|(_, ext)| {
        FORMATS.iter().any(|e| ext.eq_ignore_ascii_case(e))
    })
}

// 一般只在 assets/bg 中找图。旧剧本写了路径时沿用原来的查找方式。
pub(super) fn candidates(name: &str) -> Vec<String> {
    if name.contains(['/', '\\']) {
        return vec![format!("assets/{name}"), name.into()];
    }
    if is_image(name) {
        return vec![format!("assets/bg/{name}"), format!("assets/{name}"), name.into()];
    }
    FORMATS.iter().map(|ext| format!("assets/bg/{name}.{ext}")).collect()
}

#[derive(Default)]
pub(super) struct Editor {
    pub step: Option<usize>,
    pub preview: Option<String>,
    pub(super) files: Option<Vec<String>>,
    message: String,
}

impl App {
    fn bg_dir(&self) -> PathBuf {
        self.theme_path.parent().unwrap_or(Path::new(".")).join("assets/bg")
    }

    pub(super) fn refresh_backgrounds(&mut self) {
        self.prefetch.invalidate();
        self.textures.retain(|key, _| !key.starts_with("assets/bg/"));
        self.bg_editor.preview = None;
        self.list_backgrounds();
    }

    pub(super) fn list_backgrounds(&mut self) {
        self.bg_editor.message.clear();
        let mut files = Vec::new();
        match std::fs::read_dir(self.bg_dir()) {
            Ok(entries) => {
                for file in entries.flatten() {
                    let Ok(name) = file.file_name().into_string() else { continue };
                    if is_image(&name) && file.path().is_file() {
                        files.push(name);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => self.bg_editor.message = format!("读取目录失败：{e}"),
        }
        files.sort();
        self.bg_editor.files = Some(files);
    }

    pub(super) fn background_panel(&mut self, ui: &mut egui::Ui) {
        if self.bg_editor.files.is_none() { self.list_backgrounds(); }
        ui.heading("场景背景");
        ui.horizontal(|ui| {
            #[cfg(windows)]
            if ui.button("打开背景文件夹").clicked() {
                let dir = self.bg_dir();
                if let Err(e) = std::fs::create_dir_all(&dir)
                    .and_then(|_| std::process::Command::new("explorer.exe").arg(dir).spawn()) {
                    self.bg_editor.message = format!("打开失败：{e}");
                }
            }
            if ui.button("刷新图片").clicked() { self.refresh_backgrounds(); }
        });
        let step = self.bg_editor.step;
        if let Some(i) = step {
            ui.label(format!("当前  {} · {}", self.background, self.script.location(self.script.step_lines[i])));
        } else {
            ui.label("当前没有 bg 指令，可以预览。先在剧本里加一行 bg sunset 再重载。");
        }
        let mut picked = None;
        let selected = self.bg_editor.preview.as_ref().unwrap_or(&self.background);
        let files = self.bg_editor.files.as_deref().unwrap_or_default();
        if files.is_empty() {
            ui.label("把图片放进 assets/bg，点「刷新图片」。");
        } else {
            egui::ScrollArea::vertical().id_salt("bg_files").max_height(132.0).show(ui, |ui| {
                for name in files {
                    if ui.selectable_label(selected == name, name).clicked() {
                        picked = Some(name.clone());
                    }
                }
            });
        }
        ui.collapsing("更多场景", |ui| ui.horizontal_wrapped(|ui| {
            for (id, label) in [("sunset","夕阳"), ("night","夜晚"), ("classroom","教室"),
                                ("park","公园"), ("library","图书馆"), ("rain","雨天"), ("cafe","咖啡厅")] {
                if ui.selectable_label(selected == id, label).clicked() {
                    picked = Some(id.to_owned());
                }
            }
        }));
        if let Some(name) = picked {
            self.bg_editor.message.clear();
            if is_image(&name) && self.get_texture(ui.ctx(), &format!("assets/bg/{name}")).is_none() {
                self.bg_editor.message = format!("无法打开 {name}，请检查图片后刷新");
            } else {
                self.bg_editor.preview = Some(name);
            }
        }
        if let Some(name) = self.bg_editor.preview.clone() {
            ui.label(format!("预览  {name}"));
            ui.horizontal(|ui| {
                if let Some(i) = step {
                    if ui.button("保存到当前场景").clicked() {
                        let entry_before = self.script_text.clone();
                        match self.script.save_background(&self.story_path, &mut self.script_text, i, &name) {
                            Ok(()) => {
                                if entry_before != self.script_text {
                                    self.saved_entry = Some(self.script_text.clone());
                                }
                                self.background = name;
                                self.bg_editor.preview = None;
                                self.bg_editor.message = "已保存当前场景的背景".into();
                            }
                            Err(e) => self.bg_editor.message = e,
                        }
                    }
                }
                if ui.button("取消预览").clicked() {
                    self.bg_editor.preview = None;
                    self.bg_editor.message.clear();
                }
            });
        }
        if !self.bg_editor.message.is_empty() { ui.label(&self.bg_editor.message); }
        ui.separator();
    }
}

impl Editor {
    pub fn close(&mut self) {
        self.preview = None;
        self.files = None;
        self.message.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{script, Theme};
    use std::fs;

    #[test]
    fn click_to_preview_cancel_and_save() {
        use egui::{Context, Event, Pos2, RawInput, Rect, Vec2};
        let root = PathBuf::from(format!("target/test-bg-ui-{}", std::process::id()));
        fs::create_dir_all(root.join("assets/bg")).unwrap();
        let entry = root.join("story.txt");
        let src = "bg sunset\nhello";
        fs::write(&entry, src).unwrap();
        fs::copy("assets/chars/yuki_normal.png", root.join("assets/bg/海 边.png")).unwrap();
        let script = script::parse_project(&entry, src).unwrap();
        let mut app = App::from_script(entry.clone(), root.join("theme.toml"), Theme::default(),
                                       src.into(), String::new(), script);
        app.apply_until_text(0.0);
        let ctx = Context::default();
        let frame = |app: &mut App, events| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1024., 768.))),
                events, ..Default::default()
            };
            ctx.run(input, |ctx| {
                egui::SidePanel::right("editor").default_width(340.).show(ctx, |ui| {
                    app.background_panel(ui);
                });
            })
        };
        let click = |app: &mut App, label: &str| {
            let output = frame(app, vec![]);
            let pos = output.shapes.iter().find_map(|s| match &s.shape {
                egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
                _ => None,
            }).unwrap_or_else(|| panic!("missing button {label}"));
            for pressed in [true, false] {
                frame(app, vec![Event::PointerMoved(pos), Event::PointerButton {
                    pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default()
                }]);
            }
        };
        frame(&mut app, vec![]);
        click(&mut app, "海 边.png");
        assert_eq!(app.bg_editor.preview.as_deref(), Some("海 边.png"));
        click(&mut app, "取消预览");
        assert!(app.bg_editor.preview.is_none());
        assert_eq!(fs::read_to_string(&entry).unwrap(), src);
        click(&mut app, "海 边.png");
        click(&mut app, "保存到当前场景");
        assert_eq!(app.background, "海 边.png");
        assert_eq!(fs::read_to_string(&entry).unwrap(), "bg 海 边.png\nhello");
    }

    #[test]
    fn one_folder_and_legacy_paths() {
        assert_eq!(candidates("park")[0], "assets/bg/park.png");
        assert_eq!(candidates("雨 后.2.JPG")[0], "assets/bg/雨 后.2.JPG");
        assert_eq!(candidates("bg/park.png")[0], "assets/bg/park.png");
        assert_eq!(candidates("park.jpg")[0], "assets/bg/park.jpg");
    }

    #[test]
    fn preview_cancel_and_edit_only_the_active_route() {
        let root = PathBuf::from(format!("target/test-bg-{}", std::process::id()));
        fs::create_dir_all(root.join("routes")).unwrap();
        fs::create_dir_all(root.join("assets/bg")).unwrap();
        for name in ["雨 后.png", "雨 后.jpg", "README.md"] {
            fs::write(root.join("assets/bg").join(name), "").unwrap();
        }
        let entry = root.join("story.txt");
        let route = root.join("routes/a.txt");
        let src = "bg park\ncall side\nend\ninclude routes/a.txt";
        fs::write(&entry, src).unwrap();
        fs::write(&route, "label side:\r\n    bg park\r\n你好\r\nreturn").unwrap();
        let script = script::parse_project(&entry, src).unwrap();
        let mut app = App::from_script(entry.clone(), root.join("theme.toml"), Theme::default(),
                                       src.into(), String::new(), script);
        app.apply_until_text(0.0);
        app.refresh_backgrounds();
        assert_eq!(app.bg_editor.files.as_ref().unwrap(), &["雨 后.jpg", "雨 后.png"]);
        app.bg_editor.preview = Some("雨 后.jpg".into());
        app.bg_editor.close();
        assert_eq!(app.background, "park");
        assert!(app.bg_editor.preview.is_none());
        let i = app.bg_editor.step.unwrap();
        app.script.save_background(&entry, &mut app.script_text, i, "雨 后.png").unwrap();
        assert_eq!(fs::read_to_string(&route).unwrap(), "label side:\r\n    bg 雨 后.png\r\n你好\r\nreturn");
        assert_eq!(fs::read_to_string(&entry).unwrap(), src);
        app.script.save_background(&entry, &mut app.script_text, 0, "雨 后.jpg").unwrap();
        assert_eq!(app.script_text, fs::read_to_string(&entry).unwrap());
        assert!(app.script_text.starts_with("bg 雨 后.jpg\n"));
        fs::write(&entry, "bg changed").unwrap();
        assert!(app.script.save_background(&entry, &mut app.script_text, 0, "sunset").is_err());
        assert_eq!(fs::read_to_string(&entry).unwrap(), "bg changed");
    }
}
