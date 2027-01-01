use super::*;
use egui::{pos2, vec2, Sense, Shape, Stroke};

const INK: Color32 = Color32::from_rgb(39, 31, 44);
const PAPER: Color32 = Color32::from_rgb(255, 247, 235);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Tab { Story, Characters, Values, Background, Style, Home }

#[derive(Clone, Copy)]
enum Action { Back, History, Songs, Auto, Menu, Studio }

fn tool(ui: &mut egui::Ui, action: Action, label: &str, active: bool) -> bool {
    let width = if matches!(action, Action::Back) { 64. } else { 76. };
    let (r, response) = ui.allocate_exact_size(vec2(width, 34.), Sense::click());
    let p = ui.painter();
    if active || response.hovered() {
        p.rect_filled(r, 16., if active { PAPER } else { Color32::from_white_alpha(36) });
    }
    let ink = if active { INK } else { PAPER };
    let c = pos2(r.left() + 18., r.center().y);
    let at = |x, y| c + vec2(x, y);
    let stroke = Stroke::new(1.5_f32, ink);
    let line = |a, b| p.line_segment([a, b], stroke);
    match action {
        Action::Back => {
            line(at(-7.,0.),at(6.,0.));
            line(at(-7.,0.),at(-1.,-6.));
            line(at(-7.,0.),at(-1.,6.));
        }
        Action::History => {
            for x in [-7., 7.] {
                p.add(Shape::line(vec![at(0.,-4.), at(x,-6.), at(x,5.), at(0.,7.)], stroke));
            }
            line(at(0.,-4.), at(0.,7.));
        }
        Action::Songs => {
            for x in [-4., 5.] {
                line(at(x,-5.-x*0.2), at(x,4.-x*0.2));
                p.circle_filled(at(x-2.,4.-x*0.2), 2.6, ink);
            }
            line(at(-4.,-4.2),at(5.,-6.));
        }
        Action::Auto if active => {
            for x in [-2.5, 2.5] { line(at(x,-6.), at(x,6.)); }
        }
        Action::Auto => {
            p.add(Shape::closed_line(vec![at(-4.,-6.),at(6.,0.),at(-4.,6.)], stroke));
        }
        Action::Menu => {
            for y in [-4.5, 0., 4.5] { line(at(-7.,y),at(7.,y)); }
        }
        Action::Studio => {
            for y in [-4., 4.] {
                line(at(-7.,y),at(7.,y));
                p.circle_filled(at(y*0.7,y), 2.6, ink);
            }
        }
    }
    p.text(at(28.,0.), Align2::CENTER_CENTER, label, FontId::proportional(15.), ink);
    response.clicked()
}

impl App {
    pub(super) fn overlay_open(&self) -> bool {
        self.show_values || self.music.open || self.show_backlog || self.show_menu
    }

    pub(super) fn close_overlay(&mut self) {
        self.show_values = false;
        self.show_menu = false;
        self.confirm_restart = false;
        self.show_backlog = false;
        self.music.open = false;
    }

    pub(super) fn history(&mut self) {
        let open = !self.show_backlog;
        self.close_overlay();
        self.show_backlog = open;
    }

    pub(super) fn songs(&mut self) {
        let open = !self.music.open;
        self.close_overlay();
        if open { self.music.toggle(); }
    }

    pub(super) fn controls(&mut self, ctx: &egui::Context, stage: Rect) -> Rect {
        let area = Area::new(Id::new("tools")).order(egui::Order::Foreground)
            .movable(false).pivot(Align2::RIGHT_TOP)
            .fixed_pos(stage.right_top() + vec2(-16., 16.))
            .show(ctx, |ui| {
                let compact = CREATOR && stage.width() < 470.;
                ui.set_width(if compact { 388. } else if CREATOR { 452. } else { 376. });
                egui::Frame::none().fill(Color32::from_rgba_unmultiplied(35,26,38,217))
                    .inner_margin(egui::Margin::same(4.)).rounding(22.)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.x = 0.;
                        ui.horizontal(|ui| {
                            if CREATOR && tool(ui, Action::Studio, "创作", self.show_editor) {
                                self.show_editor = !self.show_editor;
                            }
                            if !compact && tool(ui, Action::Back, "回退", false) { self.back(); }
                            if tool(ui, Action::History, "回顾", self.show_backlog) { self.history(); }
                            if tool(ui, Action::Songs, "歌单", self.music.open) { self.songs(); }
                            if tool(ui, Action::Auto, if self.auto { "暂停" } else { "自动" }, self.auto) {
                                self.close_overlay();
                                self.auto = !self.auto;
                                self.auto_timer = 0.;
                                if self.auto { self.show_editor = false; }
                            }
                            if tool(ui, Action::Menu, "菜单", self.show_menu) {
                                let open = !self.show_menu;
                                self.close_overlay();
                                self.show_menu = open;
                            }
                        });
                    });
            });
        area.response.rect
    }

    pub(super) fn game_menu(&mut self, ctx: &egui::Context, stage: Rect, now: f64) {
        if !self.show_menu { return; }
        let mut visible = true;
        egui::Window::new("游戏菜单").open(&mut visible).collapsible(false).resizable(false)
            .anchor(Align2::CENTER_CENTER, stage.center() - ctx.screen_rect().center())
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = vec2(8., 8.);
                let item = |ui: &mut egui::Ui, title: &str| {
                    ui.add_sized([228., 38.], egui::Button::new(RichText::new(title).size(16.))).clicked()
                };
                if self.confirm_restart {
                    ui.label("未保存的进度会丢失。");
                    if item(ui, "重新开始") {
                        self.restart(now);
                        self.close_overlay();
                    }
                    if item(ui, "取消") { self.confirm_restart = false; }
                    return;
                }
                if CREATOR && stage.width() < 470. && item(ui, "回退  Backspace") {
                    self.back();
                    return;
                }
                if !self.script.voices.is_empty() && item(ui, if self.voice.enabled() { "关闭配音  T" } else { "开启配音  T" }) {
                    self.toggle_voice();
                    self.close_overlay();
                }
                if !self.values.is_empty() && item(ui, "角色数值  V") {
                    self.close_overlay();
                    self.show_values = true;
                }
                if item(ui, "存档") {
                    self.save_game();
                    self.close_overlay();
                }
                if item(ui, "读档") {
                    self.load_game(now);
                    self.close_overlay();
                }
                if !self.is_end() && self.current_choice().is_none() && item(ui, "跳至下一选项或结尾") {
                    self.close_overlay();
                    self.show_editor = false;
                    self.auto = false;
                    self.skip = true;
                }
                if item(ui, "从头开始") { self.confirm_restart = true; }
                ui.label(RichText::new("空格推进    B 回顾    M 歌单").color(Color32::from_rgb(204, 187, 198)));
            });
        if !visible { self.close_overlay(); }
    }

    pub(super) fn notice(&mut self, ctx: &egui::Context, now: f64, stage: Rect) {
        if !self.status.is_empty() {
            self.notice = Some((std::mem::take(&mut self.status), now + 3.5));
        }
        if let Some((text, until)) = &self.notice {
            if now >= *until { self.notice = None; return; }
            ctx.request_repaint_after(std::time::Duration::from_secs_f64(until - now));
            Area::new(Id::new("notice")).order(egui::Order::Tooltip).interactable(false)
                .pivot(Align2::CENTER_TOP).fixed_pos(stage.center_top() + vec2(0.,72.))
                .show(ctx, |ui| {
                    egui::Frame::none().fill(INK).rounding(10.)
                        .inner_margin(egui::Margin::symmetric(16.,10.)).show(ui, |ui| {
                            ui.set_max_width(stage.width()*0.8);
                            ui.label(RichText::new(text).size(16.).color(PAPER));
                        });
                });
        }
    }
}
