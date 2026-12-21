//! UI 模板（Theme）：创作者唯一需要调的东西，全部集中在这里。
//!
//! 两种改法，任选其一：
//! 1. 在 creator.exe 的「样式」里拖滑杆，点「保存样式」写回 theme.toml
//! 2. 直接改 theme.toml 文本，然后点「恢复已保存的样式」
//!
//! 存储格式故意不用花哨的序列化，就是 `键 = 值` 一行一个，人眼能读、能改。

use eframe::egui::Color32;
use std::path::Path;

#[derive(Clone, Debug, PartialEq)]
pub struct Theme {
    /// 主色：名字牌、选项按钮高亮、指示箭头都用它
    pub accent: Color32,
    /// 对话框背景色（不含透明度，透明度单独一档）
    pub textbox_color: Color32,
    pub textbox_opacity: f32,
    /// 对话框高度（像素）和左右边距（像素）
    pub textbox_height: f32,
    pub textbox_margin: f32,
    /// 全局圆角：对话框、按钮、名字牌统一吃这个值 —— 一个滑杆换全套风格
    pub corner_radius: f32,
    /// 三档字号
    pub text_size: f32,
    pub name_size: f32,
    pub choice_size: f32,
    /// 打字机速度：每秒显示多少字，0 = 不打字直接全显
    pub typewriter_speed: f32,
    /// 对话框压暗背景的程度 0.0~0.6
    pub dim_bg: f32,
    /// 底部「▼ 继续」小箭头
    pub show_indicator: bool,
    /// 背景上飘的花瓣（纯装饰，关掉更省电）
    pub show_petals: bool,
    /// 角色入场动画（淡入+上滑）
    pub animations: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self {
            accent: Color32::from_rgb(0xff, 0x7e, 0xb6),
            textbox_color: Color32::from_rgb(0x1a, 0x12, 0x24),
            textbox_opacity: 0.85,
            textbox_height: 168.0,
            textbox_margin: 28.0,
            corner_radius: 8.0,
            text_size: 23.0,
            name_size: 20.0,
            choice_size: 22.0,
            typewriter_speed: 55.0,
            dim_bg: 0.10,
            show_indicator: true,
            // 默认关：引擎不往创作者的画面上抢戏（背景/立绘/装饰全是创作者的）
            show_petals: false,
            animations: true,
        }
    }
}

impl Theme {
    pub fn foreground(&self) -> Color32 {
        let c = self.textbox_color;
        if 3 * c.r() as u16 + 6 * c.g() as u16 + c.b() as u16 > 1450 {
            Color32::from_rgb(35, 30, 25)
        } else {
            Color32::from_rgb(255, 249, 242)
        }
    }

    pub fn textbox_fill(&self) -> Color32 {
        let a = (self.textbox_opacity.clamp(0.0, 1.0) * 255.0) as u8;
        Color32::from_rgba_unmultiplied(
            self.textbox_color.r(),
            self.textbox_color.g(),
            self.textbox_color.b(),
            a,
        )
    }

    /// 内置预设：一键换装。数值与 themes/*.toml 文件保持一致（改一处要改两处）。
    pub fn presets() -> Vec<(&'static str, Theme)> {
        let base = Theme::default();
        let mk = |accent: (u8, u8, u8), bg: (u8, u8, u8), op: f32, radius: f32| Theme {
            accent: Color32::from_rgb(accent.0, accent.1, accent.2),
            textbox_color: Color32::from_rgb(bg.0, bg.1, bg.2),
            textbox_opacity: op,
            corner_radius: radius,
            dim_bg: 0.18,
            show_petals: false,
            ..base.clone()
        };
        vec![
            ("樱粉物语", mk((0xff, 0x7e, 0xb6), (0x1a, 0x12, 0x24), 0.82, 18.0)),
            ("深海", mk((0x4d, 0xc3, 0xff), (0x08, 0x16, 0x2a), 0.85, 12.0)),
            ("抹茶纸书", mk((0x7c, 0xb6, 0x59), (0xf5, 0xef, 0xdd), 0.92, 6.0)),
            ("暗夜紫", mk((0xb4, 0x8c, 0xff), (0x12, 0x0c, 0x26), 0.88, 24.0)),
            ("极简黑", mk((0xff, 0xff, 0xff), (0x10, 0x10, 0x10), 0.75, 4.0)),
            ("奶油橘", mk((0xff, 0x9f, 0x45), (0x26, 0x18, 0x10), 0.84, 20.0)),
        ]
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let s = format!(
            "# 在 creator.exe 的「样式」面板中预览和保存。\n\
             accent = \"{}\"\n\
             textbox_color = \"{}\"\n\
             textbox_opacity = {:.3}\n\
             textbox_height = {:.1}\n\
             textbox_margin = {:.1}\n\
             corner_radius = {:.1}\n\
             text_size = {:.1}\n\
             name_size = {:.1}\n\
             choice_size = {:.1}\n\
             typewriter_speed = {:.1}\n\
             dim_bg = {:.3}\n\
             show_indicator = {}\n\
             show_petals = {}\n\
             animations = {}\n",
            hex(self.accent),
            hex(self.textbox_color),
            self.textbox_opacity,
            self.textbox_height,
            self.textbox_margin,
            self.corner_radius,
            self.text_size,
            self.name_size,
            self.choice_size,
            self.typewriter_speed,
            self.dim_bg,
            self.show_indicator,
            self.show_petals,
            self.animations,
        );
        std::fs::write(path, s)
    }

    /// 读 theme.toml：缺键就用默认值，永远不报错崩溃（创作者手抖改坏也不怕）。
    pub fn load(path: &Path) -> Theme {
        let t = Theme::default();
        let Ok(text) = std::fs::read_to_string(path) else {
            return t;
        };
        Self::from_text(&text)
    }

    pub fn from_text(text: &str) -> Theme {
        let mut t = Theme::default();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim().trim_matches('"'));
            let number = |fallback: f32, min, max| {
                v.parse::<f32>().ok().filter(|x| x.is_finite())
                    .map(|x| x.clamp(min, max)).unwrap_or(fallback)
            };
            match k {
                "accent" => {
                    if let Some(c) = parse_hex(v) {
                        t.accent = c;
                    }
                }
                "textbox_color" => {
                    if let Some(c) = parse_hex(v) {
                        t.textbox_color = c;
                    }
                }
                "textbox_opacity" => t.textbox_opacity = number(t.textbox_opacity, 0.15, 1.),
                "textbox_height" => t.textbox_height = number(t.textbox_height, 90., 280.),
                "textbox_margin" => t.textbox_margin = number(t.textbox_margin, 0., 80.),
                "corner_radius" => t.corner_radius = number(t.corner_radius, 0., 36.),
                "text_size" => t.text_size = number(t.text_size, 14., 40.),
                "name_size" => t.name_size = number(t.name_size, 12., 36.),
                "choice_size" => t.choice_size = number(t.choice_size, 14., 36.),
                "typewriter_speed" => {
                    t.typewriter_speed = number(t.typewriter_speed, 0., 200.)
                }
                "dim_bg" => t.dim_bg = number(t.dim_bg, 0., 0.6),
                "show_indicator" => t.show_indicator = v == "true",
                "show_petals" => t.show_petals = v == "true",
                "animations" => t.animations = v == "true",
                _ => {}
            }
        }
        t
    }
}

fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}

fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.strip_prefix('#')?;
    if s.len() != 6 || !s.is_ascii() {
        return None;
    }
    let r = u8::from_str_radix(&s[0..2], 16).ok()?;
    let g = u8::from_str_radix(&s[2..4], 16).ok()?;
    let b = u8::from_str_radix(&s[4..6], 16).ok()?;
    Some(Color32::from_rgb(r, g, b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_files_roundtrip_and_bad_input_falls_back() {
        let path = std::path::PathBuf::from(format!("target/theme-{}.toml", std::process::id()));
        for item in std::fs::read_dir("themes").unwrap() {
            let file = item.unwrap().path();
            if file.extension().is_some_and(|ext| ext == "toml") {
                let t = Theme::load(&file);
                t.save(&path).unwrap();
                let reloaded = Theme::load(&path);
                assert_eq!(t.accent, reloaded.accent);
                assert_eq!(t.textbox_color, reloaded.textbox_color);
                assert_eq!(t.typewriter_speed, reloaded.typewriter_speed);
            }
        }
        std::fs::write(&path, "accent = \"#错误\"\ntext_size = NaN\ntextbox_height = -50").unwrap();
        let fallback = Theme::load(&path);
        assert_eq!(fallback.accent, Theme::default().accent);
        assert_eq!(fallback.text_size, Theme::default().text_size);
        assert_eq!(fallback.textbox_height, 90.);
    }
}
