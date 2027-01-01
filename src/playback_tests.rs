//! 用实际的 egui 输入和绘制结果检查最小窗口，不需要桌面或显卡。
use super::*;
use egui::{Event, FullOutput, Key};

#[test]
fn back_restores_branch_values_return_address_and_cast() {
    let mut s = Screen::from_text("bg park\nchar yuki shy left\nyuki: 开场\nchoice:\n- 递信 -> give\n- 等等 -> wait\nlabel give:\nfav yuki +5\nbg library\nmove yuki right\nmirror yuki on\ntouch yuki off\ncall memory\n回来了\nend\nlabel memory:\nyuki[happy]: 回忆\nreturn\nlabel wait:\n再等等\nend");
    s.app.theme.typewriter_speed = 0.;
    s.key(Key::Backspace);
    assert_eq!(s.app.backlog.len(), 1);
    s.key(Key::Space);
    let choice = s.app.idx;
    for _ in 0..3 {
        s.key(Key::Num1);
        assert_eq!(s.app.current_text().unwrap().1, "回忆");
        let stack = s.app.returns.clone();
        assert_eq!(stack.len(), 1);
        assert_eq!(s.app.values.values().copied().sum::<i32>(), 5);
        s.key(Key::Space);
        assert!(s.app.returns.is_empty());
        s.key(Key::Space);
        assert!(s.app.is_end());
        s.click("回退");
        assert_eq!(s.app.current_text().unwrap().1, "回来了");
        s.key(Key::Backspace);
        assert_eq!(s.app.returns, stack);
        assert_eq!(s.app.background, "library");
        let c = &s.app.chars["yuki"];
        assert!(c.mirrored && !c.touch && c.expr == "happy" && c.pos == "right");
        s.key(Key::Backspace);
        assert_eq!(s.app.idx, choice);
        assert_eq!(s.app.background, "park");
        assert_eq!(s.app.backlog.len(), 1);
        assert!(s.app.values.is_empty() && s.app.returns.is_empty());
        let c = &s.app.chars["yuki"];
        assert!(!c.mirrored && c.touch && c.expr == "shy" && c.pos == "left");
    }
    s.key(Key::Num2);
    assert_eq!(s.app.current_text().unwrap().1, "再等等");
    s.app.restart(s.time);
    s.app.back();
    assert_eq!(s.app.current_text().unwrap().1, "开场");
}

#[test]
#[ignore = "manual timing, run alone with --ignored --nocapture"]
fn scene_timings() {
    use std::time::{Duration, Instant};
    let dir = PathBuf::from(format!("target/scene-timings-{}", std::process::id()));
    package::export("story.txt".as_ref(), ".".as_ref(), &dir, "Cargo.toml".as_ref()).unwrap();
    for delay in [0, 0, 0, 450, 450, 450] {
        let mut s = Screen::new(App::from_package(&dir));
        std::thread::sleep(Duration::from_millis(delay));
        let draw = |s: &mut Screen, events| {
            let t = Instant::now();
            let frame = s.frame(events);
            let _ = s.ctx.tessellate(frame.shapes, 1.);
            t.elapsed().as_secs_f64() * 1000.
        };
        s.app.show_editor = false;
        let enter = |pressed| Event::Key { key: Key::Enter, physical_key: None, pressed, repeat: false, modifiers: Default::default() };
        let click = draw(&mut s, vec![enter(true), enter(false)]);
        assert!(!s.app.on_home);
        let first = draw(&mut s, vec![]);
        let hover = draw(&mut s, vec![Event::PointerMoved(egui::pos2(208., 218.))]);
        let mut peak = 0_f64;
        for _ in 0..40 {
            if s.app.is_end() { break; }
            if s.app.current_choice().is_some() { s.app.choose("park", s.time); }
            else { s.app.revealed = 999.; s.app.advance(s.time); }
            peak = peak.max(draw(&mut s, vec![Event::PointerGone]));
        }
        let warm = (0..100).map(|_| draw(&mut s, vec![])).sum::<f64>() / 100.;
        assert!(s.app.is_end() && s.app.script_error.is_empty());
        println!("UI ms (home wait {delay}ms): start {click:.3} opening {first:.3} hover {hover:.3} peak_switch {peak:.3} warm {warm:.3}");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

struct Screen {
    ctx: egui::Context,
    app: App,
    time: f64,
    size: Vec2,
}

#[test]
#[cfg(feature = "creator")]
fn studio_home_reuses_background_until_refresh() {
    let mut s = Screen::from_text("bg sunset\n开场");
    s.app.show_editor = true;
    s.app.tab = Tab::Home;
    s.frame(vec![]);
    let id = |s: &Screen| s.app.textures["assets/bg/sunset.png"].as_ref().unwrap().0.id();
    let first = id(&s);
    let mut replacements = 0;
    let start = std::time::Instant::now();
    for _ in 0..15 {
        s.frame(vec![]);
        if id(&s) != first { replacements += 1; }
    }
    println!("studio home {:.3}ms/frame, {replacements} replacements", start.elapsed().as_secs_f64()*1000./15.);
    assert_eq!(replacements, 0);
    s.click("刷新图片");
    assert_ne!(id(&s), first);
    let refreshed = id(&s);
    s.frame(vec![]);
    assert_eq!(id(&s), refreshed);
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
fn legacy_save_loading_and_new_slot_precedence() {
    use std::fs;
    let dir = PathBuf::from(format!("target/test-save-path-{}", std::process::id()));
    let out = dir.join("export");
    fs::create_dir_all(dir.join("assets")).unwrap();
    let story = dir.join("story.txt");
    fs::write(&story, "开场\n旧进度\n新进度\nend").unwrap();
    fs::write(dir.join("assets/save1.txt"), "idx=0").unwrap();
    package::export(&story, &dir, &out, "Cargo.toml".as_ref()).unwrap();
    let mut game = App::from_package(&out);
    assert!(!out.join("assets/save1.txt").exists());
    assert!(game.package.as_mut().unwrap().read("assets/save1.txt").is_none());
    fs::write(out.join("save.txt"), "idx=1").unwrap();
    game.load_game(0.);
    assert_eq!(game.current_text().unwrap().1, "旧进度");
    fs::write(out.join("save1.txt"), "idx=0").unwrap();
    game.load_game(1.);
    assert_eq!(game.current_text().unwrap().1, "开场");
    game.start_at(2, 2.);
    game.save_game();
    assert_eq!(fs::read_to_string(out.join("save1.txt")).unwrap(), "idx=0");
    assert!(out.join("assets/save1.txt").is_file());
    drop(game);
    let mut game = App::from_package(&out);
    game.load_game(3.);
    assert_eq!(game.current_text().unwrap().1, "新进度");
    drop(game);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn home_buttons_survive_export_and_skip_unrelated_opening_steps() {
    let dir = PathBuf::from(format!("target/test-home-{}-{}", std::process::id(),
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
    std::fs::create_dir_all(&dir).unwrap();
    let entry = dir.join("story.txt");
    let out = dir.join("game");
    let config = dir.join("home.ini");
    let src = "fav yuki +5\n主线\nend\nlabel bonus:\n番外故事\nend";
    std::fs::write(&entry, src).unwrap();
    let player = std::path::Path::new("Cargo.toml");
    for bad in ["button = 开始 -> bonus", "button = 番外 -> missing", "button = 漏写箭头"] {
        std::fs::write(&config, bad).unwrap();
        assert!(package::export(&entry, &dir, &out, player).is_err());
        assert!(!out.exists());
    }
    std::fs::write(&config, "title = 星夜\nbackground = night\nbutton = 番外 -> bonus").unwrap();
    let script = script::parse_project(&entry, src).unwrap();
    assert!(home::Home::load(&entry).lint(&script).is_empty());
    package::export(&entry, &dir, &out, player).unwrap();
    std::fs::write(out.join("home.ini"), "title = 替换").unwrap();
    for extra in [true, false] {
        let mut s = Screen::new(App::from_package(&out));
        assert!(s.app.values.is_empty() && s.app.backlog.is_empty());
        let frame = s.frame(vec![]);
        assert!(frame.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(t) if t.galley.text() == "星夜")));
        if extra { s.click("番外"); } else { s.key(Key::Enter); }
        assert!(!s.app.on_home);
        assert_eq!(s.app.current_text().unwrap().1, if extra { "番外故事" } else { "主线" });
        assert_eq!(s.app.values.is_empty(), extra);
        assert!(!out.join("save1.txt").exists());
        assert!(!out.join("assets/save1.txt").exists());
    }
    std::fs::remove_dir_all(dir).unwrap();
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
    assert!(screen.app.on_home && screen.app.backlog.is_empty() && screen.app.chars.is_empty());
    for key in [Key::Escape, Key::M, Key::V, Key::F1, Key::Space] {
        screen.key(key);
        assert!(screen.app.on_home && !screen.app.overlay_open() && !screen.app.show_editor);
    }
    screen.click("开始");
    assert!(!screen.app.on_home && screen.app.backlog.len() == 1);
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
    assert!(dir.join("assets/save1.txt").is_file());
    assert!(!dir.join("save1.txt").exists());
    screen.key(Key::Space);
    assert_ne!(screen.app.idx, start);
    screen.click("菜单");
    screen.click("读档");
    assert_eq!(screen.app.idx, start);
    screen.key(Key::Backspace);
    assert_eq!(screen.app.idx, start);
    assert!(screen.app.status.is_empty());
    assert!(screen.app.notice.as_ref().is_some_and(|(msg, _)| msg.contains("起点")));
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
    for (label, tab) in [("主页", Tab::Home), ("数值", Tab::Values), ("背景", Tab::Background), ("样式", Tab::Style), ("剧本", Tab::Story)] {
        screen.click(label);
        assert!(screen.app.tab == tab);
    }
    screen.key(Key::F1);
    assert!(!screen.app.show_editor);
    screen.click("创作");
    assert!(screen.app.show_editor);
    screen.click("主页");
    screen.click("开始");
    assert!(!screen.app.show_editor);
    assert_eq!(screen.app.backlog.len(), 1);
    screen.key(Key::F1);
    assert!(screen.app.show_editor && screen.app.tab == Tab::Story);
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
fn touching_another_actor_does_not_inherit_the_first_cooldown() {
    let mut s = Screen::from_text(include_str!("../examples/shake.txt"));
    s.app.script.config = values::Config::parse(include_str!("../examples/shake.values.ini").into()).unwrap();
    s.app.chars.get_mut("yuki").unwrap().move_to("center".into(), s.time, false);
    for (x, text) in [(400., "欸？"), (592., "是我呀！")] {
        s.frame(vec![Event::PointerMoved(egui::pos2(x, 218.))]);
        let frame = s.frame(vec![]);
        let bubble = frame.shapes.iter().find_map(|s| match &s.shape {
            egui::Shape::Text(t) if t.galley.text() == text => Some(t.pos.x + t.galley.size().x * 0.5),
            _ => None,
        }).unwrap();
        assert_eq!(bubble > x, x > 400.);
    }
}

#[test]
fn bubble_follows_crossing_without_switching_sides() {
    for (from, to) in [("left","right"), ("right","left")] {
        for mode in ["panic","shy"] {
            for mirror in ["on","off"] {
                let mut s = Screen::from_text(&format!("char alice shy {from}\nmirror alice {mirror}\n出发\nmove alice {to}\nshake alice {mode}\n到了"));
                s.app.script.config = values::Config::parse("[alice]\n气泡.touch = 等一下".into()).unwrap();
                for size in [Vec2::new(800.,500.), Vec2::new(1280.,760.), Vec2::new(1920.,1080.)] {
                    s.size = size;
                    s.app.restart(s.time);
                    for _ in 0..5 { s.frame(vec![Event::PointerGone]); }
                    let start_x = size.x * s.app.chars["alice"].position(s.time, true);
                    for _ in 0..3 {
                        s.frame(vec![Event::PointerMoved(egui::pos2(start_x, size.y * 0.42))]);
                    }
                    let start = s.time;
                    s.app.revealed = 999.;
                    s.app.advance(start);
                    for i in 1..=42 {
                        let now = start + i as f64 / 60.;
                        s.time = now - 0.1;
                        let x = size.x * s.app.chars["alice"].position(now, true);
                        let frame = s.frame(vec![Event::PointerMoved(egui::pos2(x, size.y * 0.42))]);
                        let body = s.portrait(&frame, "alice_touch", mirror == "on");
                        let bubble = frame.shapes.iter().find_map(|s| match &s.shape {
                            egui::Shape::Text(t) if t.galley.text() == "等一下" => Some(t.pos + t.galley.size() * 0.5),
                            _ => None,
                        }).expect("触碰气泡在走位中消失");
                        let dx = bubble.x - body.center().x;
                        assert_eq!(dx > 0., from == "left", "第 {i} 帧气泡换边，偏移 {dx}");
                        assert!((dx.abs() - body.height() * 0.27).abs() < 2.);
                    }
                    let frame = s.frame(vec![Event::PointerGone]);
                    s.portrait(&frame, "alice_shy", mirror == "on");
                    assert!(!frame.shapes.iter().any(|s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == "等一下")));
                }
            }
        }
    }
}

#[test]
fn shake_tracks_the_mirrored_sprite_and_settles() {
    for mode in ["panic", "惊恐", "shy", "脸红"] {
        let mut s = Screen::from_text(&format!("char alice normal left\nchar yuki happy right\nmirror alice on\n开始\nmove alice center\nshake alice {mode}\nalice[shy]: 你好"));
        let initial = s.frame(vec![]);
        let other = s.portrait(&initial, "yuki_happy", false);
        s.app.revealed = 999.;
        let start = s.time;
        s.app.advance(start);
        let mut max_shift = 0f32;
        for i in 1..=48 {
            s.time = start + i as f64 / 60. - 0.1;
            let now = s.time + 0.1;
            let actor = &s.app.chars["alice"];
            let offset = actor.shake_offset(now, true).unwrap_or_default();
            max_shift = max_shift.max(offset.x.abs());
            let x = 800. * actor.position(now, true);
            let hover = i % 2 == 0;
            let event = if hover { Event::PointerMoved(egui::pos2(x + offset.x, 218. + offset.y)) } else { Event::PointerGone };
            let frame = s.frame(vec![event]);
            let bounds = s.portrait(&frame, if hover { "alice_touch" } else { "alice_shy" }, true);
            assert!((bounds.center().x - x - offset.x).abs() < 0.01);
            assert_eq!(other, s.portrait(&frame, "yuki_happy", false));
            if i > 40 { assert!((bounds.center().x - 400.).abs() < 0.01); }
        }
        if matches!(mode, "panic" | "惊恐") { assert!(max_shift > 8.); }
        else { assert!((2.0..=3.5).contains(&max_shift)); }
    }
}

#[test]
fn shake_can_be_disabled_or_stopped() {
    let mut s = Screen::from_text("char yuki normal left\nshake yuki panic\n你好\nshake yuki off\n再见");
    s.app.restart(s.time);
    assert!(s.app.chars["yuki"].shake_offset(s.time + 0.02, true).is_some());
    s.app.revealed = 999.;
    s.app.advance(s.time + 0.03);
    assert!(s.app.chars["yuki"].shake.is_none());
    s.app.theme.animations = false;
    s.app.restart(s.time);
    assert!(s.app.chars["yuki"].shake.is_none());
    let mut demo = Screen::from_text(include_str!("../examples/shake.txt"));
    for _ in 0..5 {
        demo.app.revealed = 999.;
        demo.app.advance(demo.time);
    }
    assert!(demo.app.is_end() && demo.app.script_error.is_empty());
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
    for label in ["惊恐", "脸红"] {
        let frame = s.frame(vec![]);
        let base = s.portrait(&frame, "alice_shy", false);
        assert!(frame.shapes.iter().any(|shape| matches!(&shape.shape, egui::Shape::Text(t)
            if t.galley.text() == label && shape.clip_rect.contains(t.pos + t.galley.size()))), "{label} 超出面板");
        s.click(label);
        let moving = s.frame(vec![]);
        assert_ne!(base, s.portrait(&moving, "alice_shy", false));
        for _ in 0..7 { s.frame(vec![]); }
        let after = s.frame(vec![]);
        assert_eq!(base, s.portrait(&after, "alice_shy", false));
    }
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
