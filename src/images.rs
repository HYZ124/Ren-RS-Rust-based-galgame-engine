use super::*;
use std::{collections::HashSet, ops::Range, sync::mpsc};

const LOOKAHEAD: usize = 80;
const PRELOAD_BYTES: usize = 40 * 1024 * 1024;
const CACHE_BYTES: usize = 128 * 1024 * 1024;

struct Decoded {
    color: egui::ColorImage,
    mask: Option<Vec<bool>>,
}

fn decode(key: &str, data: &[u8]) -> Option<Decoded> {
    let image = image::load_from_memory(data).ok()?;
    let size = [image.width() as usize, image.height() as usize];
    if let Some(rgb) = image.as_rgb8() {
        let mask = key.starts_with("assets/chars/").then(|| vec![true; size[0] * size[1]]);
        return Some(Decoded { color: egui::ColorImage::from_rgb(size, rgb.as_raw()), mask });
    }
    let rgba = image.into_rgba8();
    let mask = key.starts_with("assets/chars/").then(|| rgba.pixels().map(|p| p[3] >= 32).collect());
    let color = egui::ColorImage::from_rgba_unmultiplied(size, rgba.as_raw());
    Some(Decoded { color, mask })
}

#[derive(Default)]
pub(super) struct Prefetch {
    range: Range<usize>,
    incoming: Option<mpsc::Receiver<(String, Decoded)>>,
    worker: Option<std::thread::JoinHandle<()>>,
    ready: HashMap<String, Decoded>,
    last_used: HashMap<String, u64>,
    frame: u64,
}

impl Prefetch {
    pub fn invalidate(&mut self) {
        self.range = 0..0;
        self.incoming = None;
        self.ready.clear();
    }
}

impl App {
    fn upcoming_images(&self) -> Vec<String> {
        let mut keys = Vec::new();
        let mut seen = HashSet::new();
        if self.on_home {
            seen.extend(background::candidates(self.home.background()));
        }
        let mut add = |key: String| {
            if !self.textures.contains_key(&key) && seen.insert(key.clone()) {
                keys.push(key);
            }
        };
        let mut names = HashSet::new();
        for id in self.chars.keys() {
            add(format!("assets/chars/{id}_touch.png"));
        }
        for step in self.script.steps.iter().skip(self.idx).take(LOOKAHEAD) {
            match step {
                Step::ShowChar { id, expr, .. } | Step::Face { id, expr } => {
                    add(format!("assets/chars/{id}_{expr}.png"));
                    add(format!("assets/chars/{id}_{expr}_touch.png"));
                    if names.insert(id) {
                        add(format!("assets/chars/{id}_touch.png"));
                        add(format!("assets/chars/{id}.png"));
                        add(format!("assets/chars/{id}_normal.png"));
                    }
                }
                Step::Background(name) => {
                    for key in background::candidates(name) { add(key); }
                }
                _ => {}
            }
        }
        keys
    }

    fn start_prefetch(&mut self, ctx: &egui::Context) {
        let keys = self.upcoming_images();
        self.prefetch.invalidate();
        self.prefetch.range = self.idx..self.idx.saturating_add(LOOKAHEAD / 2);
        if keys.is_empty() { return; }
        let root = self.theme_path.parent().unwrap_or(std::path::Path::new(".")).to_owned();
        let packaged = self.package.is_some();
        let (send, receive) = mpsc::channel();
        let ctx = ctx.clone();
        // 独立的文件句柄，后台解码不占用绘制线程或玩家正在读取的压缩包。
        let worker = std::thread::Builder::new().name("image-prefetch".into()).spawn(move || {
            let mut archive = if packaged {
                let Some(pak) = package::Package::open(&root.join("game.pak")) else { return };
                Some(pak)
            } else { None };
            let mut left = PRELOAD_BYTES;
            for key in keys {
                let data = match &mut archive {
                    Some(pak) => pak.read(&key),
                    None => std::fs::read(root.join(&key)).ok(),
                };
                let Some(bytes) = data else { continue };
                let Some((w,h)) = image::ImageReader::new(std::io::Cursor::new(&bytes))
                    .with_guessed_format().ok().and_then(|r| r.into_dimensions().ok()) else { continue };
                let cost = (w as usize).saturating_mul(h as usize).saturating_mul(5);
                if cost > left { continue; }
                let Some(image) = decode(&key, &bytes) else { continue };
                left -= cost;
                if send.send((key, image)).is_err() { break; }
                ctx.request_repaint();
            }
        });
        if let Ok(handle) = worker {
            self.prefetch.worker = Some(handle);
            self.prefetch.incoming = Some(receive);
        }
    }

    pub(super) fn prepare_images(&mut self, ctx: &egui::Context) {
        self.prefetch.frame += 1;
        if let Some(rx) = &self.prefetch.incoming {
            for (key, image) in rx.try_iter() {
                if !self.textures.contains_key(&key) { self.prefetch.ready.insert(key, image); }
            }
        }
        // 每帧最多主动上传一张。马上要用的图片仍能优先取走。
        if let Some(key) = self.prefetch.ready.keys().next().cloned() {
            self.get_texture(ctx, &key);
            if !self.prefetch.ready.is_empty() { ctx.request_repaint(); }
        }
    }

    pub(super) fn schedule_images(&mut self, ctx: &egui::Context) {
        if self.skip || self.is_end() || self.prefetch.range.contains(&self.idx) { return; }
        if self.prefetch.worker.as_ref().is_some_and(|job| !job.is_finished()) {
            ctx.request_repaint_after(std::time::Duration::from_millis(32));
            return;
        }
        self.start_prefetch(ctx);
    }

    fn trim_images(&mut self, budget: usize) {
        let mut bytes = 0;
        let mut old = Vec::new();
        for (key, value) in &self.textures {
            let Some((_, [w, h])) = value else { continue };
            let size = w * h * 4 + self.masks.get(key).map_or(0, Vec::len);
            bytes += size;
            let frame = self.prefetch.last_used.get(key).copied().unwrap_or_default();
            if frame + 1 < self.prefetch.frame { old.push((frame, key, size)); }
        }
        if bytes <= budget { return; }
        old.sort_unstable_by_key(|item| item.0);
        let mut remove = Vec::new();
        for (_, key, size) in old {
            if bytes <= budget { break; }
            remove.push(key.clone());
            bytes -= size;
        }
        for key in remove {
            self.textures.remove(&key);
            self.masks.remove(&key);
            self.prefetch.last_used.remove(&key);
        }
    }

    pub(super) fn get_texture(&mut self, ctx: &egui::Context, key: &str) -> Option<(TextureHandle, [usize; 2])> {
        if let Some(v) = self.textures.get(key) {
            if let Some(frame) = self.prefetch.last_used.get_mut(key) { *frame = self.prefetch.frame; }
            return v.clone();
        }
        let decoded = self.prefetch.ready.remove(key).or_else(|| {
            let bytes = match &mut self.package {
                Some(pak) => pak.read(key),
                None => std::fs::read(self.theme_path.parent()?.join(key)).ok(),
            }?;
            decode(key, &bytes)
        });
        let loaded = decoded.map(|image| {
            if let Some(mask) = image.mask { self.masks.insert(key.into(), mask); }
            self.prefetch.last_used.insert(key.into(), self.prefetch.frame);
            let size = image.color.size;
            (ctx.load_texture(key, image.color, egui::TextureOptions::default()), size)
        });
        self.textures.insert(key.to_string(), loaded.clone());
        if loaded.is_some() { self.trim_images(CACHE_BYTES); }
        loaded
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refresh_discards_old_work_and_eviction_keeps_recent_masks() {
        let ctx = egui::Context::default();
        let mut app = App::from_script("story.txt".into(), "theme.toml".into(), Theme::default(),
            String::new(), String::new(), script::parse_script("起点").unwrap());
        let old = "assets/chars/yuki_normal.png";
        let new = "assets/chars/alice_normal.png";
        let (send, receive) = mpsc::channel();
        app.prefetch.incoming = Some(receive);
        let data = std::fs::read(old).unwrap();
        send.send((old.into(), decode(old, &data).unwrap())).unwrap();
        app.prefetch.invalidate();
        app.prepare_images(&ctx);
        assert!(app.textures.is_empty());
        assert!(app.get_texture(&ctx, old).is_some());
        app.prefetch.frame += 2;
        assert!(app.get_texture(&ctx, new).is_some());
        app.trim_images(0);
        assert!(!app.textures.contains_key(old) && !app.masks.contains_key(old));
        assert!(app.textures.contains_key(new) && app.masks.contains_key(new));
        assert!(app.get_texture(&ctx, old).is_some());
        assert!(app.masks.contains_key(old));
    }
}
