use std::{fs::{self, File}, io::{Read, Write}, path::Path};
use zip::{write::FileOptions, ZipArchive, ZipWriter};
use crate::script;

pub struct Package {
    archive: ZipArchive<File>,
    names: std::collections::HashMap<String, String>,
}

impl Package {
    pub fn open(path: &Path) -> Option<Self> {
        let archive = ZipArchive::new(File::open(path).ok()?).ok()?;
        let names = archive.file_names().map(|name| (name.to_ascii_lowercase(), name.to_owned())).collect();
        Some(Self { archive, names })
    }

    pub fn read(&mut self, key: &str) -> Option<Vec<u8>> {
        let mut data = Vec::new();
        let key = key.replace('\\', "/");
        // 与 Windows 文件夹预览一致，例如 bg park 也能读取 Park.PNG。
        let name = self.names.get(&key.to_ascii_lowercase())?;
        self.archive.by_name(name).ok()?.read_to_end(&mut data).ok()?;
        Some(data)
    }

    pub fn text(&mut self, key: &str) -> Option<String> {
        String::from_utf8(self.read(key)?).ok()
    }
}

// 只导出游戏所需的内容，音乐放在包外，玩家可自行增减。
pub fn export(entry: &Path, root: &Path, out: &Path, player: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let (story, expanded) = script::parse_expanded(entry, &fs::read_to_string(entry)?)?;
    if story.steps.is_empty() { return Err("剧本还是空的".into()); }
    let issues = story.config.check(&story, &mut Default::default());
    if !issues.is_empty() { return Err(issues.join("；").into()); }
    if !player.is_file() { return Err("请把玩家版 EXE 放在创作者程序旁边".into()); }
    let home = crate::home::Home::load(&root.join("theme.toml"));
    let settings = home.checked_text(&story)?;
    let mut clips = std::collections::BTreeMap::new();
    for (&idx, name) in &story.voices {
        let path = root.join("assets/voice").join(name);
        if !path.is_file() {
            return Err(format!("{}：找不到配音 assets/voice/{name}", story.location(story.step_lines[idx])).into());
        }
        clips.entry(name.to_ascii_lowercase()).or_insert(name);
    }
    fs::create_dir(out)?;
    let mut archive = ZipWriter::new(File::create(out.join("game.pak"))?);
    archive.start_file("home.ini", FileOptions::default())?;
    archive.write_all(settings.as_bytes())?;
    archive.start_file("story.txt", FileOptions::default())?;
    // 作者备注只保留在工程里，留空行以保留原来的行号和段落。
    for line in expanded.lines() {
        let content = line.trim_start();
        if !content.starts_with('#') && !content.starts_with("//") {
            archive.write_all(line.as_bytes())?;
        }
        archive.write_all(b"\n")?;
    }
    if !story.config.source.is_empty() {
        archive.start_file("values.ini", FileOptions::default())?;
        for line in story.config.source.trim_start_matches('\u{feff}').lines() {
            if !line.trim_start().starts_with('#') { writeln!(archive, "{line}")?; }
        }
    }
    if root.join("theme.toml").exists() {
        archive.start_file("theme.toml", FileOptions::default())?;
        for line in fs::read_to_string(root.join("theme.toml"))?.lines() {
            if !line.trim_start().starts_with('#') { writeln!(archive, "{line}")?; }
        }
    }
    let songs = out.join("assets/music");
    fs::create_dir_all(&songs)?;
    for folder in ["assets/bg", "assets/chars", "assets/music"] {
        let dir = root.join(folder);
        if !dir.exists() { continue; }
        for item in fs::read_dir(dir)? {
            let item = item?;
            if !item.file_type()?.is_file() { continue; }
            let path = item.path();
            let ext = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
            if folder == "assets/music" {
                if ext == "mp3" { fs::copy(&path, songs.join(item.file_name()))?; }
            } else if matches!(ext.as_str(), "png" | "jpg" | "jpeg" | "webp") {
                let key = format!("{folder}/{}", item.file_name().to_string_lossy());
                archive.start_file(key, FileOptions::default().compression_method(zip::CompressionMethod::Stored))?;
                std::io::copy(&mut File::open(path)?, &mut archive)?;
            }
        }
    }
    for name in clips.values() {
        archive.start_file(format!("assets/voice/{name}"), FileOptions::default().compression_method(zip::CompressionMethod::Stored))?;
        std::io::copy(&mut File::open(root.join("assets/voice").join(name))?, &mut archive)?;
    }
    archive.finish()?;
    fs::write(out.join("许可说明.txt"), include_bytes!("../docs/NOTICES.txt"))?;
    fs::write(out.join("游戏说明.txt"), include_bytes!("../docs/玩家说明.txt"))?;
    fs::copy(player, out.join("放学后的约定.exe"))?;
    Ok(())
}
