use super::*;
use script::Shake;

impl Shake {
    fn offset(self, elapsed: f64) -> Option<Vec2> {
        let duration = match self { Self::Panic => 0.48, Self::Shy => 0.64 };
        if !(0.0..duration).contains(&elapsed) { return None; }
        let t = (elapsed / duration) as f32;
        let phase = t * std::f32::consts::TAU;
        Some(match self {
            Self::Panic => {
                let recoil = (t * 2.5).min(1.) * std::f32::consts::PI;
                let decay = (1. - t).powi(2);
                Vec2::new(12. * (phase * 4.).sin() * decay,
                    -10. * recoil.sin().powi(2) + 2. * (phase * 3.).sin() * decay)
            }
            Self::Shy => Vec2::new(3.5 * (phase * 3.).sin(), 1.5 * (phase * 2.).sin())
                * (phase * 0.5).sin(),
        })
    }
}

#[derive(Clone)]
pub(super) struct CharState {
    pub expr: String,
    pub pos: String,
    pub entered_at: f64,
    pub mirrored: bool,
    pub touch: bool,
    movement: Option<(f32, f64)>,
    pub shake: Option<(Shake, f64)>,
}

impl CharState {
    pub fn settle(&mut self) {
        self.movement = None;
        self.shake = None;
        self.entered_at = -1.;
    }

    pub fn new(expr: String, pos: String, now: f64) -> Self {
        Self { expr, pos, entered_at: now, mirrored: false, touch: true, movement: None, shake: None }
    }

    pub fn shake_offset(&self, now: f64, animated: bool) -> Option<Vec2> {
        let (kind, at) = self.shake?;
        if animated { kind.offset(now - at) } else { None }
    }

    pub fn position(&self, now: f64, animated: bool) -> f32 {
        let target = match self.pos.to_ascii_lowercase().as_str() {
            "left" | "左" => 0.26,
            "right" | "右" => 0.74,
            _ => 0.5,
        };
        if let (true, Some((from, at))) = (animated, self.movement) {
            let t = ((now - at) / 0.35).clamp(0., 1.) as f32;
            return from + (target - from) * t * t * (3. - 2. * t);
        }
        target
    }

    pub fn moving(&self, now: f64) -> bool {
        self.movement.is_some_and(|(_, at)| now - at < 0.35)
    }

    pub fn move_to(&mut self, pos: String, now: f64, animated: bool) {
        self.movement = animated.then(|| (self.position(now, true), now));
        self.pos = pos;
    }

    pub fn sprite_uv(&self) -> Rect {
        let (left, right) = if self.mirrored { (1., 0.) } else { (0., 1.) };
        Rect::from_min_max(Pos2::new(left, 0.), Pos2::new(right, 1.))
    }

    pub fn from_save(mut fields: std::str::SplitWhitespace<'_>, now: f64) -> Self {
        let mut state = Self::new(fields.next().unwrap_or("normal").into(),
                                  fields.next().unwrap_or("center").into(), now);
        state.mirrored = fields.next() == Some("1");
        state.touch = fields.next() != Some("0");
        state
    }
}

impl script::Script {
    pub(super) fn speaker<'a>(&'a self, id: &'a str, fallback: Color32) -> (&'a str, Color32) {
        match self.roles.get(&id.to_lowercase()) {
            Some(role) => (&role.name, role.color.map(|[r,g,b]| Color32::from_rgb(r,g,b)).unwrap_or(fallback)),
            None => (id, fallback),
        }
    }
}

#[derive(Default)]
pub(super) struct Browser {
    files: Option<BTreeMap<String, Vec<String>>>,
    pub id: String,
    pub expr: String,
    pos: usize,
    mirror: bool,
    preview: Option<(Shake, f64)>,
}

impl App {
    pub(super) fn draw_cast(&mut self, painter: &egui::Painter, rect: Rect, tools: Rect, now: f64) {
        let ctx = painter.ctx();
        let speaker_lower = self
            .current_text()
            .and_then(|(s, _)| s)
            .map(|s| s.to_lowercase());
        let char_list = std::mem::take(&mut self.chars);
        let bottom_y = rect.bottom() + 14.;
        let pointer = ctx.pointer_hover_pos().filter(|p| {
            rect.contains(*p) && !tools.contains(*p) && !self.overlay_open() && self.current_choice().is_none()
                && (self.is_end() || p.y < rect.bottom() - self.theme.textbox_height - self.theme.textbox_margin)
        });
        let animated = self.theme.animations;
        let mut layers = Vec::with_capacity(char_list.len());
        let mut remaining = pointer;
        self.reactions.hovered = None;
        // 从最上层检测轮廓。前景即使禁用触碰，也会挡住后面的角色。
        for (id, c) in char_list.iter().rev() {
            let speaking = speaker_lower.as_ref().is_none_or(|s| s == &id.to_lowercase());
            let enter = if animated { ((now - c.entered_at) / 0.35).clamp(0., 1.) as f32 } else { 1. };
            let shake = c.shake_offset(now, animated && !self.skip);
            if animated && (enter < 1. || c.moving(now) || shake.is_some()) { ctx.request_repaint(); }
            let offset = shake.unwrap_or_default();
            let cx = rect.left() + rect.width() * c.position(now, animated) + offset.x;
            let bottom = bottom_y + (1. - enter) * 26. + offset.y;
            let sprite = self.find_char_texture(ctx, id, &c.expr).map(|(key, mut image, size)| {
                let height = ((bottom_y - rect.top()) * 0.83).min(rect.width() * 0.80);
                let width = height * (size[0] as f32 / size[1] as f32).min(20.);
                let bounds = Rect::from_center_size(Pos2::new(cx, bottom - height / 2.), Vec2::new(width, height));
                let hit = remaining.is_some_and(|p| {
                    self.masks.get(&key).is_some_and(|mask| sprite_hit(bounds, size, mask, p, c.mirrored))
                });
                if enter > 0. && hit {
                    remaining = None;
                    if c.touch {
                        self.reactions.hovered = Some(id.clone());
                        image = self.touch_texture(ctx, id, &c.expr).unwrap_or(image);
                    }
                }
                (image, bounds)
            });
            layers.push((id, c, speaking, enter, cx, bottom, sprite));
        }
        for (id, c, speaking, enter, cx, bottom, sprite) in layers.into_iter().rev() {
            let dim = if speaking { 1. } else { 0.79 };
            if let Some((image, bounds)) = sprite {
                let shade = (255. * dim) as u8;
                let tint = Color32::from_rgba_unmultiplied(shade, shade, shade, (255. * enter) as u8);
                painter.image(image.id(), bounds, c.sprite_uv(), tint);
            } else {
                draw_placeholder(painter, id, c, cx, bottom, bottom_y - rect.top(), enter, dim);
            }
        }
        self.chars = char_list;
    }

    pub(super) fn actor_mut(&mut self, id: &str) -> Option<&mut CharState> {
        self.chars.iter_mut().find(|(key, _)| key.eq_ignore_ascii_case(id)).map(|(_, c)| c)
    }

    pub(super) fn touch_texture(&mut self, ctx: &egui::Context, id: &str, expr: &str) -> Option<TextureHandle> {
        self.get_texture(ctx, &format!("assets/chars/{id}_{expr}_touch.png"))
            .or_else(|| self.get_texture(ctx, &format!("assets/chars/{id}_touch.png")))
            .map(|(handle, _)| handle)
    }

    fn refresh_portraits(&mut self) {
        self.prefetch.invalidate();
        let dir = self.theme_path.with_file_name("assets/chars");
        let mut files = BTreeMap::<String, Vec<String>>::new();
        let mut ids: Vec<_> = self.script.roles.keys().map(String::as_str).collect();
        for step in &self.script.steps {
            if let Step::ShowChar { id, .. } = step { ids.push(id); }
        }
        ids.sort_by_key(|s| std::cmp::Reverse(s.len()));
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if !path.is_file() || !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("png")) { continue; }
                let Some(stem) = path.file_stem().and_then(|v| v.to_str()) else { continue };
                if stem.ends_with("_touch") || stem.contains(char::is_whitespace) { continue; }
                let (id, expr) = ids.iter().find_map(|&id| {
                    if stem == id { return Some((id, "normal")); }
                    stem.strip_prefix(id)?.strip_prefix('_').map(|expr| (id, expr))
                }).or_else(|| stem.rsplit_once('_')).unwrap_or((stem, "normal"));
                if !id.is_empty() && !expr.is_empty() {
                    files.entry(id.into()).or_default().push(expr.into());
                }
            }
        }
        for faces in files.values_mut() {
            faces.sort();
            faces.dedup();
            faces.sort_by_key(|e| e != "normal");
        }
        self.portraits.files = Some(files);
        self.textures.retain(|key, _| !key.starts_with("assets/chars/"));
        self.masks.clear();
    }

    pub(super) fn character_panel(&mut self, ui: &mut egui::Ui) {
        let compact = ui.ctx().screen_rect().height() < 570.;
        if compact { ui.spacing_mut().item_spacing.y = 4.; }
        ui.horizontal(|ui| {
            ui.label("assets/chars/");
            if ui.button("刷新立绘").clicked() || self.portraits.files.is_none() {
                self.refresh_portraits();
            }
        });
        let browser = &mut self.portraits;
        let Some(files) = &browser.files else { return };
        let Some(first) = files.keys().next() else {
            ui.label("放入 yuki_normal.png 和 yuki_touch.png 后刷新。");
            return;
        };
        if !files.contains_key(&browser.id) { browser.id = first.clone(); }
        ui.horizontal_wrapped(|ui| {
            for id in files.keys() {
                let (name, _) = self.script.speaker(id, self.theme.accent);
                if ui.selectable_label(browser.id == *id, name).on_hover_text(id).clicked() {
                    browser.id = id.clone();
                    browser.expr.clear();
                    browser.preview = None;
                }
            }
        });
        let faces = &files[&browser.id];
        if !faces.contains(&browser.expr) { browser.expr = faces[0].clone(); }
        ui.horizontal_wrapped(|ui| {
            for face in faces {
                ui.selectable_value(&mut browser.expr, face.clone(), face);
            }
        });
        let id = browser.id.clone();
        let expr = browser.expr.clone();
        let mirror = browser.mirror;
        let ctx = ui.ctx().clone();
        let now = ctx.input(|i| i.time);
        let motion = browser.preview.and_then(|(kind, at)| kind.offset(now - at));
        if motion.is_some() { ctx.request_repaint(); }
        if let Some((key, handle, [w, h])) = self.find_char_texture(&ctx, &id, &expr) {
            let touch = self.touch_texture(&ctx, &id, &expr);
            let height = if compact { 128. } else { 158. };
            let scale = (height / h as f32).min(ui.available_width() / w as f32);
            let size = Vec2::new(w as f32, h as f32) * scale;
            ui.vertical_centered(|ui| {
                let (r, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                let r = r.translate(motion.unwrap_or_default() * 0.6);
                let hovered = ui.rect_contains_pointer(r) && ctx.pointer_hover_pos().is_some_and(|p| {
                    self.masks.get(&key).is_some_and(|mask| sprite_hit(r, [w,h], mask, p, mirror))
                });
                let image = touch.as_ref().filter(|_| hovered).unwrap_or(&handle);
                let mut uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.,1.));
                if mirror { std::mem::swap(&mut uv.min.x, &mut uv.max.x); }
                ui.painter().image(image.id(), r, uv, Color32::WHITE);
                if !compact { ui.label(if touch.is_some() { "鼠标移到人物上试试" } else { "未配置触碰图" }); }
            });
        } else {
            ui.label("无法读取立绘，请检查 PNG 文件。");
        }
        ui.horizontal(|ui| {
            for (i, label) in ["左", "中", "右"].iter().enumerate() {
                ui.selectable_value(&mut self.portraits.pos, i, *label);
            }
            ui.checkbox(&mut self.portraits.mirror, "镜像");
        });
        let pos = ["left", "center", "right"][self.portraits.pos];
        let mut show = format!("char {id} {expr} {pos}");
        if self.portraits.mirror { show.push_str(&format!("\nmirror {id} on")); }
        ui.monospace(&show);
        ui.horizontal_wrapped(|ui| {
            for (label, cmd) in [("复制上场", show), ("复制走位", format!("move {id} {pos}")),
                                 ("复制台词", format!("{id}[{expr}]: "))] {
                if ui.button(label).clicked() {
                    ctx.copy_text(cmd);
                    self.status = "已复制，粘贴到剧本中即可".into();
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("预览并复制");
            for (label, kind, arg) in [("惊恐", Shake::Panic, "panic"), ("脸红", Shake::Shy, "shy")] {
                let cmd = format!("shake {id} {arg}");
                if ui.button(label).on_hover_text(&cmd).clicked() {
                    self.portraits.preview = self.theme.animations.then_some((kind, now));
                    ctx.copy_text(cmd);
                    self.status = if self.theme.animations { "已复制，粘贴到台词前" } else { "已复制，样式中已关闭动画" }.into();
                    ctx.request_repaint();
                }
            }
        });
    }
}
