use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::time::Duration;

pub(super) fn valid_name(name: &str) -> bool {
    !name.contains(['/', '\\', ':', '"', '\0', '\n', '\r']) && name.trim() == name
        && name.rsplit_once('.').is_some_and(|(stem, ext)| !stem.is_empty() && ext.eq_ignore_ascii_case("mp3"))
}

struct Clip {
    name: String,
    done: Sender<Result<(), String>>,
}

#[derive(Default)]
pub(super) struct Voice {
    pub(super) files: Option<Vec<String>>,
    muted: bool,
    tx: Option<Sender<Option<Clip>>>,
    current: Option<usize>,
    waiting: Option<Receiver<Result<(), String>>>,
    dirty: bool,
}

impl Voice {
    pub fn enabled(&self) -> bool { !self.muted }
    pub fn busy(&self) -> bool { self.waiting.is_some() }
    pub fn invalidate(&mut self) { self.dirty = true; }

    fn sync(&mut self, line: Option<(usize, &str)>, root: &Path, packed: bool) -> Result<(), String> {
        let idx = line.map(|(i, _)| i);
        if self.current != idx || (self.dirty && idx.is_some()) {
            self.current = idx;
            self.waiting = None;
            let command = line.map(|(_, name)| {
                let (done, reply) = mpsc::channel();
                self.waiting = Some(reply);
                Clip { name: name.to_owned(), done }
            });
            if self.tx.is_none() {
                let (tx, rx) = mpsc::channel();
                let root = root.to_owned();
                std::thread::Builder::new().name("voice".into()).spawn(move || run(rx, root, packed))
                    .map_err(|e| e.to_string())?;
                self.tx = Some(tx);
            }
            if self.tx.as_ref().unwrap().send(command).is_err() {
                self.tx = None;
                return Err("配音线程已退出".into());
            }
        }
        self.dirty = false;
        if let Some(reply) = &self.waiting {
            let result = match reply.try_recv() {
                Ok(result) => result,
                Err(TryRecvError::Disconnected) => Err("音频设备不可用".into()),
                Err(TryRecvError::Empty) => return Ok(()),
            };
            self.waiting = None;
            return result;
        }
        Ok(())
    }
}

impl super::App {
    pub(super) fn toggle_voice(&mut self) {
        if self.script.voices.is_empty() { return; }
        self.voice.muted = !self.voice.muted;
        self.auto_timer = 0.;
        self.status = if self.voice.enabled() { "配音已开启" } else { "配音已关闭" }.into();
    }

    pub(super) fn sync_voice(&mut self, ctx: &eframe::egui::Context) {
        let line = if self.voice.enabled() && !self.skip && !self.on_home {
            self.script.voices.get(&self.idx).map(|name| (self.idx, name.as_str()))
        } else { None };
        let waiting = self.voice.busy();
        let root = self.theme_path.parent().unwrap_or(Path::new("."));
        if let Err(message) = self.voice.sync(line, root, self.package.is_some()) {
            self.voice.waiting = None;
            self.voice.dirty = false;
            if super::CREATOR { self.status = format!("配音播放失败：{message}"); }
            ctx.request_repaint();
        } else if self.voice.busy() {
            ctx.request_repaint_after(Duration::from_millis(60));
        } else if waiting && self.auto {
            ctx.request_repaint();
        }
    }
}

fn run(rx: Receiver<Option<Clip>>, root: PathBuf, packed: bool) {
    let mut pak = if packed { crate::package::Package::open(&root.join("game.pak")) } else { None };
    let mut device = None;
    let mut active: Option<(Clip, Sink)> = None;
    let mut pending = None;
    loop {
        let mut next = if let Some(msg) = pending.take() {
            msg
        } else if let Some((clip, sink)) = &active {
            if sink.empty() {
                let _ = clip.done.send(Ok(()));
                active = None;
                continue;
            }
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(msg) => msg,
                Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            }
        } else {
            let Ok(msg) = rx.recv() else { break };
            msg
        };
        if let Some((_, sink)) = active.take() { sink.stop(); }
        while let Ok(newer) = rx.try_recv() { next = newer; }
        let Some(clip) = next else { continue };
        let mut load = || -> Result<_, String> {
            let key = format!("assets/voice/{}", clip.name);
            let bytes = if packed {
                pak.as_mut().and_then(|p| p.read(&key)).ok_or_else(|| format!("找不到 {key}"))?
            } else {
                std::fs::read(root.join(&key)).map_err(|e| format!("{key}：{e}"))?
            };
            let source = Decoder::new_mp3(Cursor::new(bytes)).map_err(|_| format!("无法解码 {key}"))?;
            if device.is_none() {
                device = Some(OutputStream::try_default().map_err(|_| "没有可用的音频设备")?);
            }
            let sink = Sink::try_new(&device.as_ref().unwrap().1).map_err(|_| "无法创建配音通道")?;
            Ok((sink, source))
        };
        match load() {
            Ok((sink, source)) => {
                match rx.try_recv() {
                    Ok(newer) => {
                        // 文件加载期间玩家可能已经换句。
                        pending = Some(newer);
                    }
                    Err(TryRecvError::Disconnected) => break,
                    Err(TryRecvError::Empty) => {
                        sink.append(source);
                        active = Some((clip, sink));
                    }
                }
            }
            Err(e) => { let _ = clip.done.send(Err(e)); }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{script, App, Theme};

    #[test]
    fn only_the_marked_line_gets_a_clip() {
        let plain = "label go:\nyuki[happy]: 早\n安静\nnarrate 下雨了";
        let voiced = "label go:\nvoice \"小雪 01.MP3\"\n# 注释\nyuki[happy]: 早\n安静\nvoice rain.mp3\nnarrate 下雨了";
        let s = script::parse_script(voiced).unwrap();
        assert_eq!(s.steps, script::parse_script(plain).unwrap().steps);
        assert_eq!(s.voices.len(), 2);
        assert_eq!(s.voices[&2], "小雪 01.MP3");
        assert_eq!(s.voices[&4], "rain.mp3");
        for bad in ["voice a.mp3", "voice a.mp3\nvoice b.mp3\n你好", "voice a.mp3\nlabel hi:\n你好",
            "voice a.mp3\nmove yuki left\n你好", "voice ../a.mp3\n你好", "voice a.wav\n你好",
            "voice a.mp3\nmenu:\n    \"go\":\n        jump a\nlabel a:"] {
            assert!(script::parse_script(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn auto_waits_for_clip_and_back_replays() {
        let text = "voice hello.mp3\nyuki: 第一句\n第二句\nend";
        let mut app = App::from_script("story.txt".into(), "theme.toml".into(), Theme::default(),
            text.into(), String::new(), script::parse_script(text).unwrap());
        app.show_editor = false;
        app.auto = true;
        app.theme.typewriter_speed = 0.;
        let (tx, rx) = mpsc::channel();
        app.voice.tx = Some(tx);
        let ctx = eframe::egui::Context::default();
        let mut time = 0.;
        let mut frame = |app: &mut App| {
            time += 0.1;
            let _ = ctx.run(eframe::egui::RawInput { time: Some(time), ..Default::default() }, |ctx| app.render(ctx));
        };
        for _ in 0..25 { frame(&mut app); }
        assert_eq!(app.idx, 0);
        let first = rx.try_recv().unwrap().unwrap();
        assert_eq!(first.name, "hello.mp3");
        first.done.send(Ok(())).unwrap();
        for _ in 0..15 { frame(&mut app); }
        assert!(rx.try_recv().unwrap().is_none());
        assert_eq!(app.idx, 1);
        app.back();
        frame(&mut app);
        assert!(!app.auto);
        let replay = rx.try_recv().unwrap().unwrap();
        assert_eq!(replay.name, "hello.mp3");
        app.toggle_voice();
        frame(&mut app);
        assert!(rx.try_recv().unwrap().is_none());
        assert!(!app.voice.busy());
        app.toggle_voice();
        frame(&mut app);
        let repeated = rx.try_recv().unwrap().unwrap();
        app.skip = true;
        frame(&mut app);
        assert!(rx.try_recv().unwrap().is_none());
        assert!(repeated.done.send(Ok(())).is_err());
    }

    #[test]
    #[ignore = "需要音频设备，使用无声 MP3 帧"]
    fn play_recording_from_project_and_package() {
        use std::fs;
        let root = PathBuf::from(format!("target/test-voice-audio-{}", std::process::id()));
        fs::create_dir_all(root.join("assets/voice")).unwrap();
        let mut frame = vec![0u8; 417];
        frame[..4].copy_from_slice(&[0xff, 0xfb, 0x90, 0x00]);
        fs::write(root.join("assets/voice/台词.mp3"), frame.repeat(32)).unwrap();
        let story = root.join("story.txt");
        fs::write(&story, "voice 台词.mp3\n小雪: 你好。").unwrap();
        let out = root.join("player");
        crate::package::export(&story, &root, &out, Path::new("Cargo.toml")).unwrap();
        for (dir, packed) in [(&root, false), (&out, true)] {
            let (tx, rx) = mpsc::channel();
            let worker = std::thread::spawn({
                let dir = dir.clone();
                move || run(rx, dir, packed)
            });
            let mut voice = Voice { tx: Some(tx), ..Default::default() };
            voice.sync(Some((0, "台词.mp3")), dir, packed).unwrap();
            std::thread::sleep(Duration::from_millis(150));
            voice.sync(None, dir, packed).unwrap();
            let start = std::time::Instant::now();
            voice.sync(Some((1, "台词.mp3")), dir, packed).unwrap();
            voice.waiting.take().unwrap().recv_timeout(Duration::from_secs(5)).unwrap().unwrap();
            assert!(start.elapsed() > Duration::from_millis(500));
            drop(voice);
            worker.join().unwrap();
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn export_only_referenced_clips_and_check_routes() {
        use std::fs;
        let root = PathBuf::from(format!("target/test-voice-{}", std::process::id()));
        let dir = root.join("assets/voice");
        let story = root.join("story.txt");
        let out = root.join("player");
        fs::create_dir_all(&dir).unwrap();
        fs::write(&story, "开场\ninclude extra.txt").unwrap();
        fs::write(root.join("extra.txt"), "voice 一 01.mp3\nyuki[shy]: 你好\nvoice 一 01.mp3\n旁白").unwrap();
        let export = || crate::package::export(&story, &root, &out, Path::new("Cargo.toml"));
        let error = export().unwrap_err().to_string();
        assert!(error.contains("extra.txt") && error.contains("一 01.mp3") && !out.exists());
        fs::write(dir.join("一 01.mp3"), b"clip").unwrap();
        fs::write(dir.join("unused.mp3"), b"draft").unwrap();
        export().unwrap();
        let mut app = App::from_package(&out);
        assert_eq!(app.script.voices.len(), 2);
        let pak = app.package.as_mut().unwrap();
        assert_eq!(pak.read("assets/voice/一 01.mp3").unwrap(), b"clip");
        assert!(pak.read("assets/voice/unused.mp3").is_none());
        let mut voice = Voice::default();
        voice.sync(Some((2,"一 01.mp3")), &out, true).unwrap();
        assert!(voice.waiting.take().unwrap().recv_timeout(Duration::from_secs(3)).unwrap().is_err());
        drop(voice);
        drop(app);
        fs::remove_dir_all(&root).unwrap();
    }
}
