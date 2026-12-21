use std::{fs::{self, File}, io::{Read, Write}, path::Path};
use zip::{write::FileOptions, ZipArchive, ZipWriter};
use crate::script;

pub struct Package(ZipArchive<File>);

impl Package {
    pub fn open(path: &Path) -> Option<Self> {
        ZipArchive::new(File::open(path).ok()?).ok().map(Self)
    }

    pub fn read(&mut self, key: &str) -> Option<Vec<u8>> {
        let mut data = Vec::new();
        self.0.by_name(&key.replace('\\', "/")).ok()?.read_to_end(&mut data).ok()?;
        Some(data)
    }

    pub fn text(&mut self, key: &str) -> Option<String> {
        String::from_utf8(self.read(key)?).ok()
    }
}

// 只导出游戏所需的内容，音乐放在包外，玩家可自行增减。
pub fn export(entry: &Path, root: &Path, out: &Path, player: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let (_, expanded) = script::parse_expanded(entry, &fs::read_to_string(entry)?)?;
    if !player.is_file() { return Err("请把玩家版 EXE 放在创作者程序旁边".into()); }
    fs::create_dir(out)?;
    let mut archive = ZipWriter::new(File::create(out.join("game.pak"))?);
    archive.start_file("story.txt", FileOptions::default())?;
    archive.write_all(expanded.as_bytes())?;
    if root.join("theme.toml").exists() {
        archive.start_file("theme.toml", FileOptions::default())?;
        archive.write_all(&fs::read(root.join("theme.toml"))?)?;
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
    archive.finish()?;
    fs::copy(player, out.join("放学后的约定.exe"))?;
    Ok(())
}
