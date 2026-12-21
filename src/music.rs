use eframe::egui;
use rodio::{Decoder, OutputStream, Sink};
use std::{fs, io::BufReader, path::PathBuf, time::Duration};

pub struct Music {
    dir: PathBuf,
    tracks: Vec<PathBuf>,
    current: Option<usize>,
    audio: Option<(Sink, OutputStream)>,
    volume: f32,
    repeat: bool,
    error: String,
    pub open: bool,
}

impl Music {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir, tracks: vec![], current: None, audio: None, volume: 0.35,
            repeat: false, error: String::new(), open: false }
    }

    fn refresh(&mut self) {
        let playing = self.current.map(|i| self.tracks[i].clone());
        self.error.clear();
        let files = match fs::read_dir(&self.dir) {
            Ok(files) => files,
            Err(e) => {
                self.error = format!("无法读取音乐目录：{e}");
                return;
            }
        };
        self.tracks = files.flatten().map(|f| f.path())
            .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("mp3")) && p.is_file())
            .collect();
        self.tracks.sort();
        self.current = playing.and_then(|p| self.tracks.iter().position(|t| t == &p));
        if self.current.is_none() { self.audio = None; }
    }

    pub fn toggle(&mut self) {
        self.open = !self.open;
        if self.open { self.refresh(); }
    }

    fn play(&mut self, i: usize) {
        let result = (|| -> Result<(), String> {
            let file = fs::File::open(&self.tracks[i]).map_err(|e| e.to_string())?;
            let source = Decoder::new_mp3(BufReader::new(file)).map_err(|_| "无法解码这首 MP3")?;
            if self.audio.is_none() {
                let (stream, handle) = OutputStream::try_default().map_err(|_| "未找到可用的音频输出设备")?;
                let sink = Sink::try_new(&handle).map_err(|_| "无法启动音频播放")?;
                self.audio = Some((sink, stream));
            }
            if let Some((sink, _)) = &self.audio {
                sink.clear();
                sink.set_volume(self.volume);
                sink.append(source);
                sink.play();
            }
            self.current = Some(i);
            Ok(())
        })();
        self.error = result.err().unwrap_or_default();
    }

    fn neighbor(&self, forward: bool) -> usize {
        let n = self.tracks.len();
        match self.current {
            None if forward => 0,
            None => n - 1,
            Some(i) if forward => (i + 1) % n,
            Some(i) => (i + n - 1) % n,
        }
    }

    pub fn update(&mut self, ctx: &egui::Context) {
        if let (Some((sink, _)), Some(i)) = (&self.audio, self.current) {
            if !sink.is_paused() {
                ctx.request_repaint_after(Duration::from_millis(300));
                if sink.empty() {
                    let next = if self.repeat { i } else { self.neighbor(true) };
                    self.play(next);
                    if !self.error.is_empty() { self.audio = None; self.current = None; }
                }
            }
        }
        if !self.open { return; }
        let mut visible = true;
        egui::Window::new("我的歌单").open(&mut visible).default_width(340.)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .resizable(false).collapsible(false).show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button("刷新歌单").clicked() { self.refresh(); }
                    #[cfg(windows)]
                    if ui.button("打开音乐文件夹").clicked() {
                        if let Err(e) = fs::create_dir_all(&self.dir)
                            .and_then(|_| std::process::Command::new("explorer.exe").arg(&self.dir).spawn()) {
                            self.error = e.to_string();
                        }
                    }
                });
                if self.tracks.is_empty() {
                    ui.label("把 MP3 放到 assets/music，再点刷新歌单。");
                } else {
                    let mut pick = None;
                    egui::ScrollArea::vertical().max_height(220.).show(ui, |ui| {
                        for (i, path) in self.tracks.iter().enumerate() {
                            let name = path.file_stem().unwrap_or_default().to_string_lossy();
                            if ui.selectable_label(self.current == Some(i), name.as_ref()).clicked() {
                                pick = Some(i);
                            }
                        }
                    });
                    ui.separator();
                    ui.horizontal(|ui| {
                        if ui.button("上一首").clicked() { pick = Some(self.neighbor(false)); }
                        if let Some((sink, _)) = &self.audio {
                            if sink.is_paused() {
                                if ui.button("继续").clicked() { sink.play(); }
                            } else if ui.button("暂停").clicked() { sink.pause(); }
                        } else if ui.button("播放").clicked() { pick = Some(0); }
                        if ui.button("下一首").clicked() { pick = Some(self.neighbor(true)); }
                        ui.checkbox(&mut self.repeat, "单曲循环");
                    });
                    if let Some(i) = pick { self.play(i); }
                    if ui.add(egui::Slider::new(&mut self.volume, 0.0..=1.0).show_value(false).text("音量")).changed() {
                        if let Some((sink, _)) = &self.audio { sink.set_volume(self.volume); }
                    }
                }
                if !self.error.is_empty() { ui.colored_label(egui::Color32::LIGHT_RED, &self.error); }
            });
        self.open = visible;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "需要音频设备"]
    fn device_playback() {
        let mut m = Music::new("assets/music".into());
        m.volume = 0.;
        m.toggle();
        m.play(0);
        assert!(m.error.is_empty(), "{}", m.error);
        std::thread::sleep(Duration::from_millis(450));
        let sink = &m.audio.as_ref().unwrap().0;
        assert!(sink.get_pos() > Duration::ZERO);
        sink.pause();
        assert!(sink.is_paused());
        m.play(1);
        assert!(m.error.is_empty(), "{}", m.error);
        std::thread::sleep(Duration::from_millis(450));
        assert_eq!(m.current, Some(1));
        assert!(m.audio.as_ref().unwrap().0.get_pos() > Duration::ZERO);
        m.toggle();
        assert!(!m.audio.as_ref().unwrap().0.is_paused());
    }

    #[test]
    fn playlist_and_decoding() {
        let mut m = Music::new("assets/music".into());
        m.refresh();
        assert!(m.tracks.len() >= 2);
        m.current = Some(0);
        assert_eq!(m.neighbor(false), m.tracks.len() - 1);
        m.current = Some(m.tracks.len() - 1);
        assert_eq!(m.neighbor(true), 0);
        for name in ["01-窗边的晚霞.mp3", "02-周末来信.mp3"] {
            let file = fs::File::open(m.dir.join(name)).unwrap();
            let samples = Decoder::new_mp3(BufReader::new(file)).unwrap();
            let mut peak = 0i32;
            let mut len = 0;
            for x in samples {
                peak = peak.max((x as i32).abs());
                len += 1;
            }
            assert!(len > 40 * 44100 * 2 && peak > 1000 && peak < 32767);
        }
    }
}
