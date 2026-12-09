use crate::Text;
use crate::{Game, Result, catalog::Catalog, steam::Steam};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Capsule,
    Wide,
    Hero,
    Logo,
    Icon,
}

impl Kind {
    pub fn suffix(self) -> &'static str {
        match self {
            Kind::Capsule => "p",
            Kind::Wide => "",
            Kind::Hero => "_hero",
            Kind::Logo => "_logo",
            Kind::Icon => "_icon",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Kind::Capsule => "Capsule",
            Kind::Wide => "Wide capsule",
            Kind::Hero => "Hero",
            Kind::Logo => "Logo",
            Kind::Icon => "Icon",
        }
    }

    fn store_fields(self) -> &'static [&'static str] {
        match self {
            Kind::Capsule => &["library_capsule_2x", "library_capsule"],
            Kind::Wide => &["header", "main_capsule"],
            Kind::Hero => &["library_hero_2x", "library_hero"],
            Kind::Logo => &["library_logo_2x", "library_logo"],
            Kind::Icon => &[],
        }
    }

    fn names(self) -> &'static [&'static str] {
        match self {
            Kind::Capsule => &["library_600x900_2x.jpg", "library_600x900.jpg", "library_capsule.jpg"],
            Kind::Wide => &["header.jpg", "capsule_616x353.jpg", "header_2x.jpg"],
            Kind::Hero => &["library_hero_2x.jpg", "library_hero.jpg"],
            Kind::Logo => &["logo_2x.png", "logo.png"],
            Kind::Icon => &["icon.jpg", "icon.png"],
        }
    }
}

#[derive(Clone, Debug, Serialize, PartialEq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Candidate {
    pub source: String,
    pub url: String,
    pub thumb: String,
    pub width: u32,
    pub height: u32,
    pub label: String,
    pub style: String,
    pub animated: bool,
    pub author: String,
}

const HOSTS: &[&str] = &[
    "shared.fastly.steamstatic.com",
    "cdn.fastly.steamstatic.com",
    "shared.akamai.steamstatic.com",
    "cdn.akamai.steamstatic.com",
    "cdn.cloudflare.steamstatic.com",
    "steamcdn-a.akamaihd.net",
    "cdn2.steamgriddb.com",
    "cdn.steamgriddb.com",
];

pub fn allowed_url(url: &str) -> bool {
    url.strip_prefix("https://").and_then(|rest| rest.split('/').next()).is_some_and(|host| HOSTS.contains(&host))
}

pub fn grid_id(game: &Game) -> Option<u32> {
    game.app_id.or(game.shortcut_id)
}

pub fn store_id(game: &Game) -> Option<u32> {
    game.app_id.or(game.store_id)
}

pub fn file_name(id: u32, kind: Kind, ext: &str) -> String {
    format!("{id}{}.{ext}", kind.suffix())
}

pub fn extension(bytes: &[u8]) -> Result<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        Ok("png")
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        Ok("jpg")
    } else {
        Err("Steam artwork must be a PNG or JPEG image.".into())
    }
}

pub fn validate(kind: Kind, bytes: &[u8]) -> Result<&'static str> {
    let ext = extension(bytes)?;
    if bytes.len() > 16 * 1024 * 1024 {
        return Err("The image is larger than 16 MB.".into());
    }
    let (width, height) = image::ImageReader::new(std::io::Cursor::new(bytes)).with_guessed_format().ok().and_then(|reader| reader.into_dimensions().ok()).ok_or("The image could not be read.")?;
    let ratio = width as f32 / height.max(1) as f32;
    let fits = match kind {
        Kind::Capsule => (0.5..0.8).contains(&ratio) && height >= 300,
        Kind::Wide => (1.5..2.6).contains(&ratio) && width >= 300,
        Kind::Hero => (2.0..4.0).contains(&ratio) && width >= 960,
        Kind::Logo => width >= 64 && height >= 16,
        Kind::Icon => (0.8..1.25).contains(&ratio) && width >= 16,
    };
    if !fits {
        return Err(format!("A {width}×{height} image does not fit the {} slot.", kind.label()).into());
    }
    Ok(ext)
}

fn existing(grid: &Path, id: u32, kind: Kind) -> Vec<PathBuf> {
    ["png", "jpg", "jpeg", "webp"].iter().map(|ext| grid.join(file_name(id, kind, ext))).filter(|file| file.is_file()).collect()
}

pub fn current(grid: &Path, id: u32, kind: Kind) -> Option<PathBuf> {
    existing(grid, id, kind).into_iter().next()
}

pub fn write(grid: &Path, id: u32, kind: Kind, bytes: &[u8]) -> Result<PathBuf> {
    let ext = validate(kind, bytes)?;
    fs::create_dir_all(grid).text()?;
    let file = grid.join(file_name(id, kind, ext));
    let mut temporary = tempfile::NamedTempFile::new_in(grid).text()?;
    std::io::Write::write_all(&mut temporary, bytes).text()?;
    for old in existing(grid, id, kind) {
        fs::remove_file(old).text()?;
    }
    temporary.persist(&file).text()?;
    Ok(file)
}

pub fn reset(grid: &Path, id: u32, kind: Kind) -> Result<usize> {
    let mut removed = 0;
    for file in existing(grid, id, kind) {
        fs::remove_file(file).text()?;
        removed += 1;
    }
    if kind == Kind::Logo && fs::remove_file(grid.join(format!("{id}.json"))).is_ok() {
        removed += 1;
    }
    Ok(removed)
}

pub const POSITIONS: &[&str] = &["BottomLeft", "UpperLeft", "CenterCenter", "UpperCenter", "BottomCenter"];

pub fn logo_position(grid: &Path, id: u32, position: &str, width: f32, height: f32) -> Result<PathBuf> {
    if !POSITIONS.contains(&position) {
        return Err("Unknown logo position.".into());
    }
    let file = grid.join(format!("{id}.json"));
    let body = serde_json::json!({"nVersion": 1, "logoPosition": {"pinnedPosition": position, "nWidthPct": width.clamp(10.0, 100.0), "nHeightPct": height.clamp(10.0, 100.0)}});
    fs::create_dir_all(grid).text()?;
    crate::system::write_bytes(&file, body.to_string()).text()?;
    Ok(file)
}

pub fn read_position(grid: &Path, id: u32) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(&fs::read(grid.join(format!("{id}.json"))).ok()?).ok()?;
    value["logoPosition"]["pinnedPosition"].as_str().map(str::to_owned)
}

pub fn steam_candidates(steam: Option<&Steam>, catalog: &Catalog, id: u32, kind: Kind) -> Vec<Candidate> {
    let mut found: Vec<Candidate> = Vec::new();
    let mut push = |source: &str, url: String, thumb: String, label: String| {
        if !found.iter().any(|known| known.url == url) {
            found.push(Candidate { source: source.into(), url, thumb, width: 0, height: 0, label, style: "official".into(), animated: false, author: "Steam".into() });
        }
    };
    if let Some(steam) = steam {
        for name in kind.names() {
            let Some(file) = steam.library_asset(id, &[name]) else { continue };
            let Some(thumb) = fs::read(&file).ok().and_then(|bytes| crate::catalog::thumbnail(&bytes)) else { continue };
            push("steam", format!("file:{}", file.display()), thumb, format!("Library cache · {name}"));
        }
    }
    for (field, url) in catalog.asset_urls(id).unwrap_or_default() {
        if kind.store_fields().contains(&field.as_str()) || (kind == Kind::Icon && field == "community_icon") {
            push("steam", url.clone(), url, format!("Steam store · {field}"));
        }
    }
    for name in kind.names().iter().filter(|_| kind != Kind::Icon) {
        let url = format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/{name}");
        push("steam", url.clone(), url, format!("Steam CDN · {name}"));
    }
    found
}

pub fn fetch(catalog: &Catalog, steam: Option<&Steam>, url: &str) -> Result<Vec<u8>> {
    if let Some(path) = url.strip_prefix("file:") {
        let path = Path::new(path);
        let cache = steam.map(|steam| crate::steam::clean_path(&steam.root.join("appcache").join("librarycache")));
        if !cache.is_some_and(|cache| crate::steam::clean_path(path).starts_with(cache.as_str())) {
            return Err("Only Steam's own library cache can be read this way.".into());
        }
        return fs::read(path).text();
    }
    if !allowed_url(url) {
        return Err("That image host is not allowed.".into());
    }
    catalog.download(url)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{DynamicImage, ImageFormat, RgbaImage};

    fn image(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let mut bytes = Vec::new();
        DynamicImage::ImageRgba8(RgbaImage::from_fn(width, height, |x, y| image::Rgba([(x % 255) as u8, (y % 255) as u8, 90, 255])))
            .to_rgb8()
            .write_to(&mut std::io::Cursor::new(&mut bytes), format)
            .unwrap();
        bytes
    }

    #[test]
    fn files_are_named_like_steam_and_decky() {
        assert_eq!(file_name(400, Kind::Capsule, "png"), "400p.png");
        assert_eq!(file_name(400, Kind::Wide, "jpg"), "400.jpg");
        assert_eq!(file_name(3_000_000_001, Kind::Hero, "png"), "3000000001_hero.png");
        assert_eq!(file_name(7, Kind::Logo, "png"), "7_logo.png");
        assert_eq!(file_name(7, Kind::Icon, "png"), "7_icon.png");
        let mut shortcut = crate::Game::review("Local".into(), String::new());
        shortcut.shortcut_id = Some(3_000_000_001);
        shortcut.store_id = Some(10);
        assert_eq!((grid_id(&shortcut), store_id(&shortcut)), (Some(3_000_000_001), Some(10)));
        shortcut.app_id = Some(20);
        assert_eq!((grid_id(&shortcut), store_id(&shortcut)), (Some(20), Some(20)));
    }

    #[test]
    fn writing_replaces_other_formats_and_reset_removes_them() {
        let grid = tempfile::tempdir().unwrap();
        fs::write(grid.path().join("5p.jpg"), "old").unwrap();
        let file = write(grid.path(), 5, Kind::Capsule, &image(600, 900, ImageFormat::Png)).unwrap();
        assert_eq!(file, grid.path().join("5p.png"));
        assert!(!grid.path().join("5p.jpg").exists());
        assert!(write(grid.path(), 5, Kind::Capsule, &image(920, 430, ImageFormat::Png)).unwrap_err().contains("does not fit"));
        assert_eq!(write(grid.path(), 5, Kind::Wide, &image(920, 430, ImageFormat::Jpeg)).unwrap(), grid.path().join("5.jpg"));
        assert!(write(grid.path(), 5, Kind::Hero, b"GIF89a").is_err());
        logo_position(grid.path(), 5, "UpperCenter", 40.0, 30.0).unwrap();
        assert_eq!(read_position(grid.path(), 5).as_deref(), Some("UpperCenter"));
        assert!(logo_position(grid.path(), 5, "Nowhere", 1.0, 1.0).is_err());
        write(grid.path(), 5, Kind::Logo, &image(400, 150, ImageFormat::Png)).unwrap();
        assert_eq!(reset(grid.path(), 5, Kind::Logo).unwrap(), 2);
        assert_eq!(reset(grid.path(), 5, Kind::Capsule).unwrap(), 1);
        assert!(current(grid.path(), 5, Kind::Wide).is_some());
    }

    #[test]
    fn only_steam_and_steamgriddb_hosts_are_downloaded() {
        assert!(allowed_url("https://cdn2.steamgriddb.com/grid/a.png"));
        assert!(allowed_url("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/1/header.jpg"));
        assert!(!allowed_url("http://cdn2.steamgriddb.com/grid/a.png"));
        assert!(!allowed_url("https://cdn2.steamgriddb.com.evil.example/a.png"));
    }
}
