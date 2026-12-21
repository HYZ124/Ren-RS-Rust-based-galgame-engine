//! 用实际的 egui 输入和绘制结果检查最小窗口，不需要桌面或显卡。
use super::*;
use egui::{Event, FullOutput, Key};

struct Screen {
    ctx: egui::Context,
    app: App,
    time: f64,
}

impl Screen {
    fn new(app: App) -> Self {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let mut screen = Self { ctx, app, time: 0. };
        for _ in 0..6 { screen.frame(vec![]); }
        screen
    }

    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        self.time += 0.1;
        let input = egui::RawInput {
            time: Some(self.time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 500.))),
            events, ..Default::default()
        };
        self.ctx.run(input, |ctx| self.app.render(ctx))
    }

    fn click(&mut self, label: &str) {
        // 等待弹窗确定尺寸后再读取按钮位置。
        for _ in 0..3 { self.frame(vec![]); }
        let frame = self.frame(vec![]);
        let pos = frame.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == label => Some(t.pos + t.galley.size() * 0.5),
            _ => None,
        }).unwrap_or_else(|| panic!("找不到按钮 {label}"));
        assert!(self.ctx.screen_rect().contains(pos), "{label} 在窗口以外");
        self.frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos, button: egui::PointerButton::Primary, pressed, modifiers: Default::default(),
            }]);
        }
    }

    fn key(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key, physical_key: None, pressed, repeat: false, modifiers: Default::default(),
            }]);
        }
    }

    #[cfg(not(feature = "creator"))]
    fn check_sprite(&mut self, pos: Pos2, name: &str) {
        let frame = self.frame(vec![Event::PointerMoved(pos)]);
        let tex = &self.app.textures[&format!("assets/chars/{name}.png")];
        let id = tex.as_ref().unwrap().0.id();
        assert!(frame.shapes.iter().any(|s| matches!(&s.shape,
            egui::Shape::Mesh(mesh) if mesh.texture_id == id)), "应显示 {name}");
    }
}

#[test]
#[cfg(not(feature = "creator"))]
fn exported_player_interactions_and_endings() {
    use egui::pos2;
    use std::{fs, path::Path};
    let dir = PathBuf::from(format!("target/test-player-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    // 此测试只加载资源，使用小文件代替可执行文件。
    package::export(Path::new("story.txt"), Path::new("."), &dir, Path::new("Cargo.toml")).unwrap();
    assert!(!dir.join("story.txt").exists() && !dir.join("creator.exe").exists());
    assert!(dir.join("assets/music/01-窗边的晚霞.mp3").is_file());
    let mut screen = Screen::new(App::from_package(&dir));
    assert!(screen.app.package.as_mut().unwrap().read("assets/bg/Park.PNG").is_some());
    assert!(!screen.app.script_text.contains("F1"));
    let start = screen.app.idx;
    screen.key(Key::F1);
    assert!(!screen.app.show_editor);
    screen.check_sprite(pos2(208., 218.), "yuki_touch");
    screen.check_sprite(pos2(208., 390.), "yuki_happy");
    screen.check_sprite(pos2(592., 218.), "alice_touch");
    screen.check_sprite(pos2(20., 60.), "alice_normal");
    for label in ["歌单", "回顾", "菜单"] {
        screen.click(label);
        assert!(screen.app.overlay_open(), "没有打开 {label}");
        screen.check_sprite(pos2(208., 218.), "yuki_happy");
        screen.key(Key::Escape);
        assert!(!screen.app.overlay_open());
        assert_eq!(screen.app.idx, start);
    }
    screen.click("菜单");
    screen.click("存档");
    assert!(dir.join("save1.txt").is_file());
    screen.key(Key::Space);
    assert_ne!(screen.app.idx, start);
    screen.click("菜单");
    screen.click("读档");
    assert_eq!(screen.app.idx, start);
    screen.click("自动");
    assert!(screen.app.auto);
    screen.click("暂停");
    assert!(!screen.app.auto);
    screen.click("菜单");
    screen.click("从头开始");
    screen.click("取消");
    assert!(screen.app.show_menu && !screen.app.confirm_restart);
    screen.key(Key::Escape);
    for (label, scene) in [("去图书馆看书", "library"), ("在公园散步", "park"), ("先回教室拿伞", "classroom")] {
        screen.click("菜单");
        screen.click("跳至下一选项或结尾");
        screen.click(label);
        assert_eq!(screen.app.background, scene);
        for _ in 0..6 { screen.frame(vec![]); }
        assert!(screen.app.textures[&format!("assets/bg/{scene}.png")].is_some());
        if scene == "library" {
            screen.check_sprite(pos2(208., 218.), "yuki_touch");
            screen.check_sprite(pos2(20., 60.), "yuki_shy");
        }
        for _ in 0..40 {
            if screen.app.is_end() { break; }
            screen.key(Key::Space);
        }
        assert!(screen.app.is_end() && screen.app.returns.is_empty());
        screen.click("再读一次");
        assert_eq!(screen.app.idx, start);
    }
    drop(screen);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg(feature = "creator")]
fn studio_tabs_and_preview() {
    let path = PathBuf::from("story.txt");
    let text = std::fs::read_to_string(&path).unwrap();
    let script = script::parse_project(&path, &text).unwrap();
    let mut screen = Screen::new(App::from_script(path, "theme.toml".into(), Theme::default(),
        text, String::new(), script));
    for (label, tab) in [("背景", Tab::Background), ("样式", Tab::Style), ("剧本", Tab::Story)] {
        screen.click(label);
        assert!(screen.app.tab == tab);
    }
    screen.key(Key::F1);
    assert!(!screen.app.show_editor);
    screen.click("创作");
    assert!(screen.app.show_editor);
}
