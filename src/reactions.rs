use super::*;
use std::hash::BuildHasher;
use std::time::Duration;

#[derive(Default)]
pub(super) struct Reactions {
    pub hovered: Option<String>,
    previous_hover: Option<String>,
    active: Option<Bubble>,
    next: f64,
    cooldown: HashMap<String, f64>,
    previous_text: String,
}

struct Bubble {
    id: String,
    text: String,
    at: f64,
    expression: String,
    touch: bool,
    side: f32,
}

fn random(n: usize) -> usize {
    std::collections::hash_map::RandomState::new().hash_one(0u8) as usize % n
}

impl Reactions {
    fn update(&mut self, now: f64, chars: &BTreeMap<String, CharState>, cfg: &values::Config, animated: bool) {
        let entered = self.hovered != self.previous_hover;
        self.previous_hover.clone_from(&self.hovered);
        if self.next == 0. { self.next = now + 0.9; }
        if self.active.as_ref().is_some_and(|b| now - b.at >= 1.8
            || (b.touch && self.hovered.as_ref() != Some(&b.id))
            || chars.get(&b.id).is_none_or(|c| !b.touch && c.expr != b.expression)) {
            self.active = None;
        }
        let touch = self.hovered.as_ref().filter(|id| entered && self.cooldown.get(*id).is_none_or(|&until| now >= until))
            .and_then(|id| cfg.bubbles.get(&(id.clone(), "touch".into())).map(|words| (id, words)));
        let (id, words) = if let Some(pair) = touch {
            self.cooldown.insert(pair.0.clone(), now + 1.8);
            pair
        } else {
            if now < self.next { return; }
            let candidates: Vec<_> = chars.iter().filter_map(|(id, c)| {
                cfg.bubbles.get(&(id.clone(), c.expr.clone()))
                    .or_else(|| cfg.bubbles.get(&(id.clone(), "*".into())))
                    .map(|words| (id, words))
            }).collect();
            if candidates.is_empty() { self.next = now + 1.; return; }
            candidates[random(candidates.len())]
        };
        let mut i = random(words.len());
        if words[i] == self.previous_text { i = (i + 1) % words.len(); }
        self.previous_text.clone_from(&words[i]);
        // 同一条气泡保持朝向，避免人物越过中线时跳到另一侧。
        let x = chars[id].position(now, animated);
        let destination = chars[id].position(now, false);
        let neighbor = chars.iter().filter(|(other, _)| *other != id)
            .map(|(_, c)| c.position(now, false) - destination)
            .filter(|gap| gap.abs() < 0.36 && *gap != 0.)
            .min_by(|a, b| a.abs().total_cmp(&b.abs()));
        let side = match neighbor {
            Some(gap) => -gap.signum(),
            None if x <= 0.5 => 1.,
            None => -1.,
        };
        self.active = Some(Bubble { id: id.clone(), text: words[i].clone(), at: now, side,
            expression: chars[id].expr.clone(), touch: touch.is_some() });
        self.next = now + 4. + random(3000) as f64 / 1000.;
    }
}

impl App {
    pub(super) fn draw_reactions(&mut self, painter: &egui::Painter, rect: Rect, tools: Rect, now: f64) {
        if self.overlay_open() || self.skip || self.current_choice().is_some() || self.is_end() {
            self.reactions.active = None;
            self.reactions.next = now + 1.;
            return;
        }
        let ctx = painter.ctx();
        let age = (now - self.changes.0) as f32;
        if !self.changes.1.is_empty() && age < 1.8 {
            let fade = ((1.8 - age) * 2.5).clamp(0., 1.);
            let mut y = rect.top() + 16.;
            for text in &self.changes.1 {
                let galley = painter.layout_no_wrap(text.clone(), FontId::proportional(16.),
                    alpha_of(self.theme.accent, fade));
                let size = galley.size() + Vec2::new(24., 10.);
                if rect.left() + size.x + 22. > tools.left() { y = y.max(tools.bottom() + 6.); }
                let card = Rect::from_min_size(Pos2::new(rect.left()+16., y), size);
                painter.rect_filled(card, 14., alpha_of(Color32::from_rgb(39,31,44), fade * 0.95));
                painter.galley(card.min + Vec2::new(12.,5.), galley, Color32::WHITE);
                y += size.y + 4.;
            }
            ctx.request_repaint_after(Duration::from_millis(16));
            self.reactions.active = None;
            self.reactions.next = now + 0.45;
            return;
        }
        if self.script.config.bubbles.is_empty() || self.chars.is_empty() {
            self.reactions = Default::default();
            return;
        }
        self.reactions.update(now, &self.chars, &self.script.config, self.theme.animations);
        let Some(Bubble { id, text, at, side, .. }) = &self.reactions.active else {
            ctx.request_repaint_after(Duration::from_secs_f64((self.reactions.next-now).max(0.01)));
            return;
        };
        let Some(c) = self.chars.get(id) else { return };
        let t = (now - at) as f32;
        let animated = self.theme.animations;
        let alpha = if animated { (t / 0.16).min((1.8-t)/0.38).clamp(0.,1.) } else { 1. };
        let rise = if animated { 12. * (1.-t/0.35).max(0.).powi(2) - 3. * (t*4.).sin() } else { 0. };
        let ink = alpha_of(Color32::from_rgb(46,34,48), alpha);
        let paper = alpha_of(Color32::from_rgb(255,247,235), 0.97*alpha);
        let galley = painter.layout(text.clone(), FontId::proportional(17.), ink, 180.);
        let size = galley.size() + Vec2::new(26.,14.);
        let x = rect.left() + rect.width() * c.position(now, animated);
        let height = ((rect.height()+14.) * 0.83).min(rect.width()*0.80);
        let offset = c.shake_offset(now, animated).unwrap_or_default();
        let head = rect.bottom()+14.-height + offset.y;
        let side = *side;
        if rect.width() < size.x + 16. { return; }
        let cx = (x + offset.x + side * height * 0.27).clamp(rect.left()+size.x/2.+8., rect.right()-size.x/2.-8.);
        let top = if cx + size.x/2. > tools.left() { tools.bottom()+6. } else { rect.top()+10. };
        let y = (head + height * 0.12 + rise).max(top+size.y/2.);
        let card = Rect::from_center_size(Pos2::new(cx, y), size);
        let tip = card.center_bottom() - Vec2::new(side*size.x*0.18, 1.);
        painter.add(egui::Shape::convex_polygon(vec![tip-Vec2::new(7.,0.),tip+Vec2::new(7.,0.),
            tip+Vec2::new(-side*6.,9.)], paper, egui::Stroke::NONE));
        painter.rect_filled(card, 15., paper);
        painter.galley(card.min + Vec2::new(13.,7.), galley, ink);
        ctx.request_repaint_after(if animated { Duration::from_millis(16) } else { Duration::from_secs_f32((1.8-t).max(0.01)) });
    }
}
