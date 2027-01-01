use super::*;
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct History(VecDeque<Checkpoint>);

struct Checkpoint {
    idx: usize,
    returns: Vec<usize>,
    background: String,
    bg_step: Option<usize>,
    chars: BTreeMap<String, CharState>,
    values: BTreeMap<values::Key, i32>,
    backlog_len: usize,
}

impl App {
    pub(super) fn remember(&mut self) {
        let history = &mut self.history_steps.0;
        if history.len() >= 100 { history.pop_front(); }
        history.push_back(Checkpoint {
            idx: self.idx,
            returns: self.returns.clone(),
            background: self.background.clone(),
            bg_step: self.bg_editor.step,
            chars: self.chars.clone(),
            values: self.values.clone(),
            backlog_len: self.backlog.len(),
        });
    }

    pub(super) fn back(&mut self) {
        self.auto = false;
        self.auto_timer = 0.;
        self.skip = false;
        self.close_overlay();
        let Some(old) = self.history_steps.0.pop_back() else {
            self.status = "已经到本次阅读的起点".into();
            return;
        };
        self.idx = old.idx;
        self.returns = old.returns;
        self.background = old.background;
        self.prev_background = self.background.clone();
        self.bg_editor.step = old.bg_step;
        self.bg_editor.preview = None;
        self.chars = old.chars;
        for c in self.chars.values_mut() {
            c.settle();
        }
        self.values = old.values;
        self.changes = Default::default();
        self.reactions = Default::default();
        self.backlog.truncate(old.backlog_len);
        self.entered_idx = self.current_text().map(|_| self.idx);
        self.revealed = f32::MAX;
        self.voice.invalidate();
    }

    pub(super) fn reset_reading(&mut self) {
        self.history_steps.0.clear();
        self.voice.invalidate();
    }
}
