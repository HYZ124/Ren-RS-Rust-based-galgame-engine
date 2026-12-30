//! 用实际的 egui 输入和绘制结果检查最小窗口，不需要桌面或显卡。
use super::*;
use egui::{Event, FullOutput, Key};

struct Screen {
    ctx: egui::Context,
    app: App,
    time: f64,
    size: Vec2,
}

impl Screen {
    fn new(app: App) -> Self {
        let ctx = egui::Context::default();
        configure_style(&ctx);
        let mut screen = Self { ctx, app, time: 0., size: Vec2::new(800., 500.) };
        for _ in 0..6 { screen.frame(vec![]); }
        screen
    }

    fn frame(&mut self, events: Vec<Event>) -> FullOutput {
        self.time += 0.1;
        let input = egui::RawInput {
            time: Some(self.time),
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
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
    assert!(!dir.join("values.ini").exists());
    assert_eq!(screen.app.values[&("yuki".into(), "傲娇值".into())], 20);
    screen.key(Key::V);
    assert!(screen.app.show_values);
    screen.key(Key::Space);
    screen.key(Key::V);
    assert!(!screen.app.show_values);
    screen.click("菜单");
    screen.click("角色数值  V");
    assert!(screen.app.show_values && !screen.app.show_menu);
    screen.key(Key::Escape);
    assert_eq!(screen.app.idx, start);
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
    verify_packaged_portraits(&mut screen);
    drop(screen);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
#[cfg(not(feature = "creator"))]
fn keyboard_routes_and_character_interactions() {
    let path = PathBuf::from("examples/characters.txt");
    let text = std::fs::read_to_string(&path).unwrap();
    let script = script::parse_project(&path, &text).unwrap();
    assert!(script.lint().is_empty());
    let app = App::from_script(path, "theme.toml".into(), Theme::default(), text, String::new(), script);
    let mut screen = Screen::new(app);
    let frame = screen.frame(vec![]);
    assert!(frame.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "小雪")));
    screen.app.revealed = 999.;
    screen.key(Key::Space);
    for _ in 0..5 { screen.frame(vec![]); }
    screen.check_sprite(egui::pos2(400., 218.), "yuki_shy");
    screen.app.revealed = 999.;
    screen.key(Key::Space);
    for _ in 0..5 { screen.frame(vec![]); }
    screen.check_sprite(egui::pos2(208., 218.), "yuki_touch");
    screen.check_sprite(egui::pos2(592., 218.), "alice_touch");
    screen.app.revealed = 999.;
    screen.key(Key::Space);
    screen.key(Key::M);
    screen.key(Key::Num1);
    assert!(screen.app.current_choice().is_some());
    screen.key(Key::Escape);
    screen.key(Key::Num9);
    assert!(screen.app.current_choice().is_some());
    screen.key(Key::Num2);
    assert_eq!(screen.app.chars["alice"].expr, "shy");
    assert!(screen.app.current_text().unwrap().1.contains("一人一半"));
}

#[test]
#[cfg(feature = "creator")]
fn studio_tabs_and_preview() {
    let path = PathBuf::from("story.txt");
    let text = std::fs::read_to_string(&path).unwrap();
    let script = script::parse_project(&path, &text).unwrap();
    let mut screen = Screen::new(App::from_script(path, "theme.toml".into(), Theme::default(),
        text, String::new(), script));
    let before = screen.app.script_text.clone();
    screen.click("角色");
    screen.click("Yuki");
    screen.click("shy");
    assert_eq!(screen.app.portraits.id, "yuki");
    assert_eq!(screen.app.portraits.expr, "shy");
    assert_eq!(screen.app.script_text, before);
    assert_eq!(screen.app.chars["yuki"].expr, "happy");
    for (label, tab) in [("数值", Tab::Values), ("背景", Tab::Background), ("样式", Tab::Style), ("剧本", Tab::Story)] {
        screen.click(label);
        assert!(screen.app.tab == tab);
    }
    screen.key(Key::F1);
    assert!(!screen.app.show_editor);
    screen.click("创作");
    assert!(screen.app.show_editor);
}

// 验证绘制结果的贴图、方向和位置，避免只检查角色状态而漏掉显示错误。
impl Screen {
    fn portrait(&self, frame: &FullOutput, name: &str, mirrored: bool) -> Rect {
        let path = format!("assets/chars/{name}.png");
        let texture = self.app.textures.get(&path).and_then(|v| v.as_ref())
            .unwrap_or_else(|| panic!("未加载 {path}")).0.id();
        let mesh = frame.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Mesh(mesh) if mesh.texture_id == texture => Some(mesh),
            _ => None,
        }).unwrap_or_else(|| panic!("未绘制 {path}"));
        let rect = mesh.calc_bounds();
        for v in &mesh.vertices {
            assert_eq!(v.uv.x > 0.5, (v.pos.x > rect.center().x) != mirrored);
        }
        rect
    }

    fn from_text(src: &str) -> Self {
        let mut app = App::from_script("story.txt".into(), "theme.toml".into(), Theme::default(),
            src.into(), String::new(), script::parse_script(src).unwrap());
        app.show_editor = false;
        Self::new(app)
    }
}

#[test]
fn expressions_and_hover_bubbles() {
    fn shows(frame: &FullOutput, text: &str) -> bool {
        frame.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == text))
    }
    let mut s = Screen::from_text("char yuki happy left\nmirror yuki on\n午后");
    s.app.script.config = values::Config::parse("[yuki]\n气泡 = 默认\n气泡.happy = 开心\n气泡.touch = 触碰".into()).unwrap();
    for _ in 0..5 {
        s.app.restart(s.time);
        for _ in 0..14 { s.frame(vec![]); }
        assert!(shows(&s.frame(vec![]), "开心"));
        s.frame(vec![Event::PointerMoved(egui::pos2(208., 218.))]);
        assert!(shows(&s.frame(vec![]), "触碰"));
        assert!(!shows(&s.frame(vec![Event::PointerGone]), "触碰"));
        s.key(Key::M);
        for _ in 0..75 { assert!(!shows(&s.frame(vec![]), "开心")); }
        s.key(Key::Escape);
    }
}

#[test]
fn mirrored_walk_hover_and_exit() {
    let mut s = Screen::from_text("char alice happy left\n起点\nmove alice right\nmirror alice on\nalice[shy]: 到了");
    let still = egui::pos2(208., 218.);
    for _ in 0..12 {
        s.app.restart(s.time);
        for _ in 0..5 { s.frame(vec![]); }
        let frame = s.frame(vec![Event::PointerMoved(still)]);
        s.portrait(&frame, "alice_touch", false);
        s.app.revealed = 999.;
        s.app.advance(s.time);
        let mut last_x = 208.;
        for face in ["alice_touch", "alice_shy", "alice_shy"] {
            let frame = s.frame(vec![]);
            let rect = s.portrait(&frame, face, true);
            assert!(rect.center().x > last_x && rect.center().x < 592.);
            last_x = rect.center().x;
        }
        let frame = s.frame(vec![]);
        let rect = s.portrait(&frame, "alice_shy", true);
        assert!((rect.center().x - 592.).abs() < 0.1);
        let mask = &s.app.masks["assets/chars/alice_shy.png"];
        let [w,h] = s.app.textures["assets/chars/alice_shy.png"].as_ref().unwrap().1;
        let i = (0..w*h/2).find(|&i| mask[i] && !mask[(i/w)*w + w-1-i%w]).unwrap();
        let u = (i%w) as f32 + 0.5;
        let y = rect.top() + ((i/w) as f32 + 0.5) * rect.height() / h as f32;
        let offset = u * rect.width() / w as f32;
        for _ in 0..5 {
            for (event, name) in [
                (Event::PointerMoved(egui::pos2(rect.right()-offset, y)), "alice_touch"),
                (Event::PointerMoved(egui::pos2(rect.left()+offset, y)), "alice_shy"),
                (Event::PointerMoved(egui::pos2(592., 218.)), "alice_touch"),
                (Event::PointerGone, "alice_shy"),
            ] {
                let frame = s.frame(vec![event]);
                assert_eq!(s.portrait(&frame, name, true), rect);
            }
        }
        assert_eq!(s.app.chars["alice"].expr, "shy");
    }
}

#[test]
fn only_front_portrait_reacts_at_overlap() {
    let mut s = Screen::from_text("char alice normal center\nchar yuki happy center\nmirror yuki on\n两个人");
    let frame = s.frame(vec![Event::PointerMoved(egui::pos2(400., 218.))]);
    s.portrait(&frame, "yuki_touch", true);
    s.portrait(&frame, "alice_normal", false);
    s.app.chars.get_mut("yuki").unwrap().touch = false;
    let frame = s.frame(vec![]);
    s.portrait(&frame, "yuki_happy", true);
    s.portrait(&frame, "alice_normal", false);
    s.app.chars.remove("yuki");
    let frame = s.frame(vec![]);
    s.portrait(&frame, "alice_touch", false);
}

#[cfg(feature = "creator")]
#[test]
fn studio_mirror_and_restore() {
    let mut s = Screen::from_text("char yuki happy left\n测试");
    s.key(Key::F1);
    s.click("角色");
    s.click("alice");
    s.click("shy");
    for i in 0..10 {
        s.click("镜像");
        let mirror = i % 2 == 0;
        let frame = s.frame(vec![Event::PointerGone]);
        let rect = s.portrait(&frame, "alice_shy", mirror);
        for label in ["复制上场", "复制走位", "复制台词"] {
            assert!(frame.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(t)
                if t.galley.text() == label && shape.clip_rect.contains(t.pos + t.galley.size()))),
                "{label} 超出面板");
        }
        for _ in 0..5 {
            let frame = s.frame(vec![Event::PointerMoved(rect.center())]);
            s.portrait(&frame, "alice_touch", mirror);
            let frame = s.frame(vec![Event::PointerMoved(Pos2::ZERO)]);
            s.portrait(&frame, "alice_shy", mirror);
        }
    }
    assert_eq!(s.app.chars["yuki"].expr, "happy");
}

#[cfg(not(feature = "creator"))]
fn verify_packaged_portraits(s: &mut Screen) {
    for size in [Vec2::new(800., 500.), Vec2::new(1280., 760.), Vec2::new(1920., 1080.)] {
        s.size = size;
        for id in ["alice", "yuki"] {
            s.app.chars.clear();
            let mut c = CharState::new("normal".into(), "center".into(), 0.);
            for mirrored in [false, true] {
                c.mirrored = mirrored;
                for (pos, frac) in [("left", 0.26), ("center", 0.5), ("right", 0.74)] {
                    c.move_to(pos.into(), s.time, true);
                    s.app.chars.insert(id.into(), c.clone());
                    for _ in 0..4 { s.frame(vec![Event::PointerGone]); }
                    for expr in ["normal", "happy", "shy", "sad", "surprise"] {
                        s.app.chars.get_mut(id).unwrap().expr = expr.into();
                        let name = format!("{id}_{expr}");
                        let frame = s.frame(vec![]);
                        let r = s.portrait(&frame, &name, mirrored);
                        assert!((r.center().x - size.x * frac).abs() < 0.01);
                        let head = egui::pos2(r.center().x, r.top() + r.height() * 0.3);
                        let frame = s.frame(vec![Event::PointerMoved(head)]);
                        s.portrait(&frame, &format!("{id}_touch"), mirrored);
                        let frame = s.frame(vec![Event::PointerMoved(egui::pos2(5., 5.))]);
                        s.portrait(&frame, &name, mirrored);
                    }
                }
            }
        }
    }
}
