use super::*;

impl App {
    pub(super) fn studio(&mut self, ctx: &egui::Context, now: f64) {
        if !CREATOR || !self.show_editor { return; }
        egui::SidePanel::right("editor")
            .default_width(354.).width_range(320.0..=(ctx.screen_rect().width()-440.).max(320.))
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8., 9.);
                ui.spacing_mut().button_padding = Vec2::new(9., 5.);
                ui.add_space(8.);
                ui.horizontal(|ui| {
                    ui.heading("创作");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("导出玩家版").on_hover_text("仅导出已保存的内容").clicked() {
                            self.export_game();
                        }
                    });
                });
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 4.;
                    ui.spacing_mut().button_padding.x = 6.;
                    for (tab, text) in [(Tab::Home, "主页"), (Tab::Story, "剧本"), (Tab::Characters, "角色"), (Tab::Values, "数值"),
                                        (Tab::Background, "背景"), (Tab::Style, "样式")] {
                        ui.selectable_value(&mut self.tab, tab, RichText::new(text).size(16.));
                    }
                });
                ui.separator();
                egui::ScrollArea::vertical().id_salt(self.tab as usize).show(ui, |ui| {
                    match self.tab {
                        Tab::Home => self.home_tab(ui),
                        Tab::Values => self.values_tab(ui, now),
                        Tab::Story => self.story_tab(ui, now),
                        Tab::Characters => self.character_panel(ui),
                        Tab::Background => self.background_panel(ui),
                        Tab::Style => self.style_tab(ui),
                    }
                });
            });
    }

    fn export_game(&mut self) {
        if self.home.dirty() {
            self.status = "请先保存主页。".into();
            return;
        }
        if self.value_editor.as_ref().is_some_and(values::Editor::dirty) {
            self.status = "请先保存数值配置。".into();
            return;
        }
        if self.saved_entry.as_ref() != Some(&self.script_text) || self.bg_editor.preview.is_some()
            || self.theme != Theme::load(&self.theme_path) {
            self.status = "请先保存剧本、样式，或结束背景预览再导出。".into();
            return;
        }
        let root = self.theme_path.parent().unwrap_or(std::path::Path::new("."));
        let out = (1..).map(|i| root.join(format!("玩家版-{i}"))).find(|p| !p.exists()).unwrap();
        let Ok(exe) = std::env::current_exe() else {
            self.status = "找不到程序所在目录".into();
            return;
        };
        let player = exe.with_file_name("rust-galgame-engine.exe");
        self.status = match package::export(&self.story_path, root, &out, &player) {
            Ok(()) => format!("已导出到 {}", out.file_name().unwrap().to_string_lossy()),
            Err(e) => format!("导出失败：{e}"),
        };
    }

    fn style_tab(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new("一键预设").strong());
        egui::Grid::new("presets").num_columns(3).show(ui, |ui| {
            for (i, (name, preset)) in Theme::presets().into_iter().enumerate() {
                if ui.button(name).clicked() {
                    self.theme = preset;
                    self.status = format!("已应用预设：{}", name);
                }
                if i % 3 == 2 { ui.end_row(); }
            }
        });
        ui.collapsing("本地主题", |ui| {
            let theme_dir = self
                .theme_path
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
                    self.status = format!("已加载 themes/{}.toml", stem);
                }
            }
        });
        ui.separator();
        let t = &mut self.theme;
        ui.horizontal(|ui| {
            ui.color_edit_button_srgba(&mut t.accent);
            ui.label("强调色");
            ui.color_edit_button_srgba(&mut t.textbox_color);
            ui.label("对话框底色");
        });
        ui.add(egui::Slider::new(&mut t.textbox_opacity, 0.15..=1.0).text("对话框透明度"));
        ui.add(egui::Slider::new(&mut t.textbox_height, 90.0..=280.0).text("对话框高度"));
        ui.add(egui::Slider::new(&mut t.textbox_margin, 0.0..=80.0).text("边距"));
        ui.add(egui::Slider::new(&mut t.corner_radius, 0.0..=36.0).text("全局圆角"));
        ui.add(egui::Slider::new(&mut t.text_size, 14.0..=40.0).text("正文字号"));
        ui.add(egui::Slider::new(&mut t.name_size, 12.0..=36.0).text("名字字号"));
        ui.add(egui::Slider::new(&mut t.choice_size, 14.0..=36.0).text("选项字号"));
        ui.add(egui::Slider::new(&mut t.typewriter_speed, 0.0..=200.0).text("打字机速度（0=全显）"));
        ui.add(egui::Slider::new(&mut t.dim_bg, 0.0..=0.6).text("背景压暗"));
        ui.checkbox(&mut t.show_indicator, "显示继续提示");
        ui.checkbox(&mut t.show_petals, "飘落花瓣");
        ui.checkbox(&mut t.animations, "入场动画");
        if ui.button("保存样式").clicked() {
            match self.theme.save(&self.theme_path) {
                Ok(_) => { self.theme = Theme::load(&self.theme_path); self.status = "样式已保存".into(); }
                Err(e) => self.status = format!("保存失败：{}", e),
            }
        }
        if ui.button("恢复已保存的样式").clicked() {
            self.theme = Theme::load(&self.theme_path);
            self.status = "theme.toml 已重载".into();
        }
        ui.separator();
    }

    fn story_tab(&mut self, ui: &mut egui::Ui, now: f64) {
        ui.collapsing("逐句配音（可选）", |ui| {
            let dir = self.theme_path.with_file_name("assets/voice");
            ui.label("点击 MP3 复制指令，粘贴到对应台词或旁白的上一行。保存并重载后试听。");
            #[cfg(windows)]
            if ui.button("打开配音文件夹").clicked() {
                if let Err(e) = std::fs::create_dir_all(&dir)
                    .and_then(|_| std::process::Command::new("explorer.exe").arg(&dir).spawn()) {
                    self.status = e.to_string();
                }
            }
            if ui.button("刷新配音").clicked() { self.voice.files = None; }
            let files = self.voice.files.get_or_insert_with(|| {
                let mut names: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten()
                    .filter(|f| f.file_type().is_ok_and(|t| t.is_file()))
                    .filter_map(|f| f.file_name().into_string().ok())
                    .filter(|name| voice::valid_name(name)).collect();
                names.sort();
                names
            });
            if files.is_empty() { ui.label("把录音放进 assets/voice/，每句一个 MP3。"); }
            egui::ScrollArea::vertical().id_salt("voice_files").max_height(136.).show(ui, |ui| {
                for name in files.iter() {
                    if ui.button(name).clicked() {
                        ui.ctx().copy_text(format!("voice {name}\n"));
                        self.status = format!("已复制 voice {name}");
                    }
                }
            });
        });
        ui.collapsing("跳到故事线", |ui| {
            ui.label("按上次重载的内容预览，保留当前场景和数值，清空返回记录。");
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
                self.reset_reading();
                self.auto = false;
                self.skip = false;
                self.idx = idx;
                self.entered_idx = None;
                self.returns.clear();
                self.apply_until_text(now);
            }
        });
        ui.collapsing("剧本速查", |ui| {
            ui.monospace("shake yuki panic  惊恐急抖\nshake yuki shy    脸红轻颤");
            ui.label("数值变化、条件跳转和随机气泡请在「数值」页设置。");
            ui.monospace("role yuki 小雪 #ffccaa\nyuki[happy]: 明天见！\nmove yuki center\nmirror yuki on\ntouch yuki off");
            ui.monospace("face yuki shy     换表情\ncall memory       插入支线\nreturn            返回调用处\njump ending       跳转\nend               结束全剧\ninclude routes/weekend.txt");
        });
        egui::ScrollArea::vertical()
            .id_salt("script_edit")
            .max_height((ui.available_height().min(430.0) - 48.).max(200.))
            .show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut self.script_text)
                        .desired_width(f32::INFINITY)
                        .desired_rows(13)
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
            if ui.button("保存剧本").clicked() {
                match self.sync_entry(true) {
                    Ok(_) => {
                        self.script_error.clear();
                        self.status = "入口剧本已保存".into();
                    }
                    Err(e) => self.script_error = e,
                }
            }
            if ui.button("重载并预览").clicked() {
                self.reload_script_from_text(now);
            }
        });
        ui.label(RichText::new("预览从头开始，包含编辑框的改动。").color(Color32::from_rgb(204, 187, 198)));
    }
}
