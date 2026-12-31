use crate::Text;
use crate::{
    Game, Result,
    steam::{Shortcut, clean_path},
};
use base64::{Engine, engine::general_purpose::STANDARD};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{
    collections::BTreeSet,
    fs,
    io::Cursor,
    path::{Path, PathBuf},
};
use walkdir::WalkDir;
#[cfg(windows)]
use windows_sys::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};

pub struct Catalog {
    web: std::sync::Arc<dyn crate::system::Web>,
    vault: Option<std::sync::Arc<dyn crate::system::Vault>>,
}

pub struct Art {
    pub suffix: String,
    pub bytes: Vec<u8>,
}

pub fn thumbnail(bytes: &[u8]) -> Option<String> {
    if bytes.len() > 5 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::new(Cursor::new(bytes)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(4096);
    limits.max_image_height = Some(4096);
    reader.limits(limits);
    let preview = reader.decode().ok()?.thumbnail(260, 390);
    let mut encoded = Cursor::new(Vec::new());
    preview.write_to(&mut encoded, image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}", STANDARD.encode(encoded.into_inner())))
}

#[derive(Default, Deserialize, specta::Type)]
#[serde(default, rename_all = "camelCase")]
struct Override {
    display_name: Option<String>,
    name: Option<String>,
    executable: Option<PathBuf>,
    working_directory: Option<PathBuf>,
    store_id: Option<u32>,
    args: Vec<String>,
}

struct Candidate {
    target: PathBuf,
    title: Option<String>,
    score: i32,
}

pub fn store_tags(page: &str) -> Vec<String> {
    let Some(start) = page.find("InitAppTagModal(").and_then(|at| page[at..].find('[').map(|offset| at + offset)) else { return Vec::new() };
    let mut depth = 0;
    let mut end = None;
    for (offset, character) in page[start..].char_indices() {
        match character {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(start + offset + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    end.and_then(|end| serde_json::from_str::<Vec<Value>>(&page[start..end]).ok()).unwrap_or_default().iter().filter_map(|tag| tag["name"].as_str().map(str::to_owned)).take(20).collect()
}

pub fn normalized(text: &str) -> String {
    text.chars().filter(|character| character.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

#[cfg(not(windows))]
fn version_title(_: &Path) -> Option<String> {
    None
}

#[cfg(windows)]
fn version_title(path: &Path) -> Option<String> {
    use std::{ffi::c_void, os::windows::ffi::OsStrExt};
    let path: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    let mut unused = 0;
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), &raw mut unused) };
    if size == 0 || size > 1_048_576 {
        return None;
    }
    let mut buffer = vec![0_u8; size as usize];
    if unsafe { GetFileVersionInfoW(path.as_ptr(), 0, size, buffer.as_mut_ptr().cast()) } == 0 {
        return None;
    }
    let mut keys = Vec::new();
    let translation: Vec<u16> = "\\VarFileInfo\\Translation".encode_utf16().chain([0]).collect();
    let mut pointer: *mut c_void = std::ptr::null_mut();
    let mut length = 0;
    if unsafe { VerQueryValueW(buffer.as_ptr().cast(), translation.as_ptr(), &raw mut pointer, &raw mut length) } != 0 && !pointer.is_null() && length >= 4 {
        let pair = unsafe { std::slice::from_raw_parts(pointer.cast::<u16>(), 2) };
        keys.push(format!("{:04x}{:04x}", pair[0], pair[1]));
    }
    keys.push("040904b0".into());
    keys.push("040904e4".into());
    for property in ["ProductName", "FileDescription"] {
        for language in &keys {
            let query: Vec<u16> = format!("\\StringFileInfo\\{language}\\{property}").encode_utf16().chain([0]).collect();
            if unsafe { VerQueryValueW(buffer.as_ptr().cast(), query.as_ptr(), &raw mut pointer, &raw mut length) } == 0 || pointer.is_null() || length < 2 {
                continue;
            }
            let text = unsafe { std::slice::from_raw_parts(pointer.cast::<u16>(), length as usize - 1) };
            let text = String::from_utf16_lossy(text).trim().to_owned();
            let lower = text.to_lowercase();
            if text.len() >= 4 && !["launcher", "unreal engine", "bootstrap", "engine", "prerequisite", "uninstall", "editor"].iter().any(|term| lower.contains(term)) {
                return Some(text);
            }
        }
    }
    None
}

const ARCH_64: &[&str] = &["x64", "win64", "bin64", "x86_64", "amd64"];
const ARCH_OTHER: &[&str] = &["x86", "win32", "bin32", "bin", "binaries", "retail", "binaries_x64", "game"];

fn arch_folder(path: &Path) -> bool {
    let title = name(path).to_ascii_lowercase();
    ARCH_64.contains(&title.as_str()) || ARCH_OTHER.contains(&title.as_str())
}

fn blocked_folder(entry: &walkdir::DirEntry) -> bool {
    if entry.depth() == 0 || !entry.file_type().is_dir() {
        return false;
    }
    let folder = entry.file_name().to_string_lossy().to_ascii_lowercase();
    ["engine", "_redist", "_commonredist", "redistributables", "support", "tools", "plugins", "easyanticheat", "battleye", "installers", "prerequisites", "thirdparty", "directx", "content", "extras"]
        .contains(&folder.as_str())
}

#[cfg(windows)]
fn native_launcher(_: &Path) -> bool {
    false
}
#[cfg(unix)]
fn native_launcher(path: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let extension = path.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    matches!(extension.as_str(), "" | "sh" | "x86_64" | "bin" | "appimage") && path.metadata().is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}
pub(crate) fn executable(path: &Path) -> bool {
    if !path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) && !native_launcher(path) {
        return false;
    }
    let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
    !["unins", "setup", "install", "update", "patch", "crash", "crs-", "dxsetup", "dxwebsetup", "vc_redist", "easyanticheat", "ue4prereq", "unrealprereq", "report", "helper"]
        .iter()
        .any(|prefix| stem.starts_with(prefix))
        && !["benchmark", "installer", "uninstall", "crashreport", "server", "editor"].iter().any(|suffix| stem.ends_with(suffix))
}

fn candidates(folder: &Path) -> Vec<Candidate> {
    let directory = normalized(&name(folder));
    let mut result = Vec::new();
    for entry in WalkDir::new(folder).max_depth(5).follow_links(false).into_iter().filter_entry(|entry| !blocked_folder(entry)).filter_map(std::result::Result::ok) {
        let p = entry.path();
        if !entry.file_type().is_file() || !executable(p) {
            continue;
        }
        let filename = name(p).to_ascii_lowercase();
        let shipping = filename.ends_with("-shipping.exe");
        let parent = p.parent().map_or_default(|parent| name(parent).to_ascii_lowercase());
        let win64 = ARCH_64.contains(&parent.as_str());
        let arch = win64 || ARCH_OTHER.contains(&parent.as_str());
        let depth = entry.depth();
        let bundle = cfg!(target_os = "macos") && parent == "macos" && p.ancestors().nth(2).and_then(Path::file_name).is_some_and(|part| part == "Contents");
        if depth > 1 && !shipping && !arch && !bundle {
            continue;
        }
        let title = version_title(p);
        let stem = normalized(p.file_stem().unwrap_or_default().to_string_lossy().split("-Win64-Shipping").next().unwrap_or_default());
        let related = stem.len() >= 5 && (directory.contains(&stem) || stem.contains(&directory));
        let mut score = if depth == 1 { 5 } else { 2 };
        if shipping {
            score += 4;
        }
        if win64 {
            score += 4;
        }
        if related {
            score += 4;
        }
        if title.is_some() {
            score += 5;
        }
        if filename.contains("launcher") && title.is_none() {
            score -= 3;
        }
        result.push(Candidate { target: p.to_owned(), title, score });
    }
    result.sort_by(|a, b| b.score.cmp(&a.score).then(a.target.cmp(&b.target)));
    result
}

fn children(folder: &Path) -> Vec<PathBuf> {
    let Ok(items) = fs::read_dir(folder) else { return Vec::new() };
    let mut paths: Vec<_> = items
        .filter_map(std::result::Result::ok)
        .filter_map(|item| {
            let ty = item.file_type().ok()?;
            (ty.is_dir() && !ty.is_symlink()).then(|| item.path())
        })
        .collect();
    paths.sort();
    paths
}

pub fn is_game_folder(path: &Path) -> bool {
    let title = name(path);
    if title.is_empty() || title.starts_with(['_', '.']) {
        return false;
    }
    !["Cargo.toml", "package.json", ".git", "src-tauri", "fit-import-ignore"].iter().any(|marker| path.join(marker).exists())
}

pub fn game_folders(root: &Path) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = children(root).into_iter().filter(|folder| is_game_folder(folder)).collect();
    for extra in crate::settings::current().extra_game_folders {
        let extra = PathBuf::from(extra);
        if extra.is_dir() && !extra.starts_with(root) && !folders.contains(&extra) {
            folders.push(extra);
        }
    }
    folders
}

pub fn grid_art(grid: &Path, file_stem: &str) -> Option<PathBuf> {
    ["png", "jpg", "jpeg"].iter().map(|ext| grid.join(format!("{file_stem}.{ext}"))).find(|file| file.is_file())
}

fn install_roots(top: &Path, installed: &[Shortcut]) -> Vec<PathBuf> {
    if top.join("fit-import.json").is_file() {
        return vec![top.to_owned()];
    }
    let mut nested = Vec::new();
    let parent = clean_path(top) + std::path::MAIN_SEPARATOR_STR;
    for row in installed {
        let target = clean_path(&row.target);
        if let Some(part) = target.strip_prefix(&parent).and_then(|relative| relative.split_once(std::path::MAIN_SEPARATOR))
            && let Some(child) = children(top).into_iter().find(|child| (if cfg!(windows) { name(child).eq_ignore_ascii_case(part.0) } else { name(child) == part.0 }) && !arch_folder(child))
            && !nested.contains(&child)
        {
            nested.push(child);
        }
    }
    let has_root_launcher = fs::read_dir(top).is_ok_and(|entries| entries.filter_map(std::result::Result::ok).any(|entry| entry.file_type().is_ok_and(|ty| ty.is_file()) && executable(&entry.path())));
    if has_root_launcher {
        return vec![top.to_owned()];
    }
    let contained: Vec<_> = children(top)
        .into_iter()
        .filter(|directory| {
            let title = name(directory).to_ascii_lowercase();
            if arch_folder(directory) || ["engine", "gameface", "support", "content", "tools", "plugins", "redistributables"].contains(&title.as_str()) || title.starts_with('_') {
                return false;
            }
            fs::read_dir(directory).is_ok_and(|entries| entries.filter_map(std::result::Result::ok).any(|entry| entry.file_type().is_ok_and(|ty| ty.is_file()) && executable(&entry.path())))
        })
        .collect();
    for folder in contained {
        if !nested.contains(&folder) {
            nested.push(folder);
        }
    }
    if nested.len() > 1 { nested } else { vec![top.to_owned()] }
}

fn safe_path(folder: &Path, relative: &Path) -> Result<PathBuf> {
    if relative.is_absolute() || relative.components().any(|part| matches!(part, std::path::Component::ParentDir | std::path::Component::Prefix(_))) {
        return Err("The override must use a path inside the game folder.".into());
    }
    let base = folder.canonicalize().text()?;
    let target = folder.join(relative).canonicalize().text()?;
    if !target.starts_with(&base) {
        return Err("The override points outside the game folder.".into());
    }
    Ok(PathBuf::from(target.to_string_lossy().trim_start_matches(r"\\?\")))
}

fn useful_words(title: &str) -> BTreeSet<String> {
    title
        .replace(['\'', '’'], "")
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .filter(|word| !["a", "an", "the", "of", "and", "for", "game", "pc", "windows"].contains(&word.as_str()))
        .collect()
}

impl Catalog {
    pub fn new() -> Result<Self> {
        Ok(Self::with(std::sync::Arc::new(crate::system::HttpWeb::new()?)).with_vault(std::sync::Arc::new(crate::system::HostVault)))
    }

    pub fn with(web: std::sync::Arc<dyn crate::system::Web>) -> Self {
        Self { web, vault: None }
    }

    pub fn with_vault(mut self, vault: std::sync::Arc<dyn crate::system::Vault>) -> Self {
        self.vault = Some(vault);
        self
    }

    pub fn sgdb(&self) -> Option<crate::sgdb::Sgdb> {
        let (_, key) = self.vault.as_ref()?.load(crate::credentials::SGDB)?;
        crate::sgdb::Sgdb::with(self.web.clone(), crate::sgdb::BASE, &key).ok()
    }

    fn json(&self, url: &str, query: &[(&str, String)]) -> Result<Value> {
        self.web.get(url, query, &[])?.json()
    }

    fn store_items(&self, id: u32) -> Result<Value> {
        let query = json!({
            "ids": [{"appid": id}], "context": {"language": "english", "country_code": "US"},
            "data_request": {"include_assets": true}
        })
        .to_string();
        self.json("https://api.steampowered.com/IStoreBrowseService/GetItems/v1/", &[("input_json", query)])
    }

    fn match_title(&self, hints: &[String]) -> Result<(u32, String)> {
        let mut terms = Vec::new();
        for hint in hints {
            if !terms.contains(hint) {
                terms.push(hint.clone());
            }
        }
        if let Some(fallback) = hints.last() {
            let words: Vec<_> = fallback.split_whitespace().collect();
            if words.len() >= 3 && words[0].len() <= 3 {
                terms.push(words[1..].join(" "));
            }
        }
        let mut matches = Vec::new();
        for term in terms {
            let items = self.store_search(&term)?;
            let term_words = useful_words(&term);
            for item in &items {
                let (Some(id), Some(title)) = (item["id"].as_u64().and_then(|id| u32::try_from(id).ok()), item["name"].as_str()) else { continue };
                if item["type"] != "app" {
                    continue;
                }
                let words = useful_words(title.trim());
                let rank = if hints.iter().any(|hint| normalized(hint) == normalized(title)) {
                    100
                } else if term_words.len() >= 3 && term_words.is_subset(&words) && words.len() <= term_words.len() + 2 {
                    70 - words.len() as i32
                } else {
                    continue;
                };
                if !matches.iter().any(|(previous, _, _)| *previous == id) {
                    matches.push((id, rank, title.trim().to_owned()));
                }
            }
            if matches.iter().filter(|(_, rank, _)| *rank == 100).count() == 1 {
                break;
            }
        }
        matches.sort_by_key(|item| std::cmp::Reverse(item.1));
        match matches.as_slice() {
            [(id, _, title), rest @ ..] if rest.first().is_none_or(|runner_up| runner_up.1 < matches[0].1) => Ok((*id, title.clone())),
            _ => Err("No confident Steam match. Set a name or storeId in this game's fit-import.json.".into()),
        }
    }

    pub fn discover(&self, root: &Path, grid: &Path, installed: &[Shortcut], mut report: impl FnMut(Game)) -> Vec<Game> {
        let mut games = Vec::new();
        for top in game_folders(root) {
            for folder in install_roots(&top, installed) {
                let folder_name = name(&folder);
                let prefix = clean_path(&folder) + std::path::MAIN_SEPARATOR_STR;
                let existing: Vec<_> = installed.iter().filter(|row| clean_path(&row.target).starts_with(&prefix) && row.target.is_file()).collect();
                if !existing.is_empty() {
                    for row in existing {
                        let cover = grid_art(grid, &format!("{}p", row.id)).and_then(|file| fs::read(file).ok()).and_then(|bytes| thumbnail(&bytes));
                        let mut game = Game::existing(row.name.clone(), row.target.clone(), cover, row.id);
                        game.cwd = if row.start_dir.as_os_str().is_empty() { row.target.parent().unwrap_or(&folder).to_owned() } else { row.start_dir.clone() };
                        game.steam_options = Some(row.options.clone());
                        game.folder = folder.clone();
                        report(game.clone());
                        games.push(game);
                    }
                    continue;
                }
                let mut display_name = None;
                let discovered = (|| -> Result<Game> {
                    let config = folder.join("fit-import.json");
                    let settings: Override = if config.is_file() { serde_json::from_slice(&fs::read(config).text()?).text()? } else { Override::default() };
                    display_name = settings.display_name;
                    let (target, version) = if let Some(relative) = settings.executable {
                        let target = safe_path(&folder, &relative)?;
                        if !target.is_file() || !executable(&target) {
                            return Err("The override does not point to a game executable.".into());
                        }
                        let version = version_title(&target);
                        (target, version)
                    } else {
                        let files = candidates(&folder);
                        let best = files.first().ok_or("No likely launcher was found.")?;
                        if files.get(1).is_some_and(|next| best.score - next.score < 3) {
                            return Err("Multiple likely launchers. Right-click this game and choose Select another executable.".into());
                        }
                        (best.target.clone(), best.title.clone())
                    };
                    if settings.args.iter().any(|arg| arg.is_empty() || arg.chars().any(|c| c == '"' || c.is_whitespace() || c.is_control())) {
                        return Err("Each launch argument must be a single token, such as -dx12.".into());
                    }
                    let cwd = match settings.working_directory {
                        Some(relative) => safe_path(&folder, &relative)?,
                        None => target.parent().ok_or("No game working directory.")?.to_owned(),
                    };
                    if !cwd.is_dir() {
                        return Err("The working directory is not a folder.".into());
                    }
                    let hints: Vec<_> = [settings.name.clone(), version, Some(folder_name.clone())].into_iter().flatten().collect();
                    let (store_id, title) = if let Some(id) = settings.store_id.filter(|id| *id != 0) {
                        (id, settings.name.unwrap_or_else(|| hints[0].clone()))
                    } else {
                        match self.match_title(&hints) {
                            Ok(matched) => matched,
                            Err(reason) => {
                                let mut game = Game::review(display_name.clone().unwrap_or_else(|| folder_name.clone()), reason.to_string());
                                game.target = target;
                                game.cwd = cwd;
                                game.args = settings.args;
                                return Ok(game);
                            }
                        }
                    };
                    let mut game = Game::new(display_name.clone().unwrap_or(title), target, cwd, store_id, settings.args);
                    game.folder = folder.clone();
                    report(game.clone());
                    game.cover = self.fetch_artwork(store_id, true).ok().and_then(|images| images.first().and_then(|image| thumbnail(&image.bytes)));
                    Ok(game)
                })();
                let mut game = discovered.unwrap_or_else(|error| Game::review(display_name.unwrap_or(folder_name), error.to_string()));
                game.folder = folder.clone();
                report(game.clone());
                games.push(game);
            }
        }
        games
    }

    pub fn artwork(&self, id: u32, title: &str) -> Result<Vec<Art>> {
        let mut images = self.fetch_artwork(id, false)?;
        if !images.iter().any(|image| image.suffix.starts_with("p.")) {
            let chosen = crate::covers::steam_cover(None, self, id, title)?;
            images.insert(0, Art { suffix: "p.png".into(), bytes: chosen.png });
        }
        Ok(images)
    }

    pub fn portrait(&self, id: u32) -> Result<Vec<u8>> {
        let mut sources = crate::covers::steam_sources(None, self, id);
        sources.retain(|(name, _)| !name.ends_with("header.jpg"));
        sources.into_iter().find_map(|(_, fetch)| fetch().ok().filter(|bytes| crate::covers::inspect(bytes).is_ok())).ok_or_else(|| "Steam did not provide a usable portrait.".into())
    }

    pub fn download(&self, url: &str) -> Result<Vec<u8>> {
        self.web.get(url, &[], &[])?.success()
    }

    pub fn portrait_url(&self, id: u32) -> Result<String> {
        let data = self.store_items(id)?;
        let assets = &data["response"]["store_items"][0]["assets"];
        let base = format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{id}/");
        let mut urls: Vec<String> = ["library_capsule_2x", "library_capsule"]
            .iter()
            .filter_map(|field| assets[*field].as_str())
            .filter(|asset| !asset.contains("..") && asset.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c)))
            .map(|asset| format!("{base}{asset}"))
            .collect();
        urls.extend(["library_600x900_2x.jpg", "library_600x900.jpg"].iter().map(|name| format!("{base}{name}")));
        urls.into_iter()
            .find(|url| self.download(url).is_ok_and(|bytes| crate::covers::inspect(&bytes).is_ok_and(|(_, shape)| shape == crate::covers::Shape::Portrait)))
            .ok_or_else(|| "Steam has no usable public portrait for this game.".into())
    }

    pub fn igdb_cover_url(&self, title: &str) -> Result<String> {
        let wanted = normalized_title(title);
        let bucket: String = wanted.chars().take(2).filter(char::is_ascii_alphanumeric).collect();
        let base = "https://raw.githubusercontent.com/LizardByte/GameDB/gh-pages";
        let index = self.json(&format!("{base}/buckets/{}.json", if bucket.is_empty() { "@" } else { &bucket }), &[])?;
        let id = index
            .as_object()
            .into_iter()
            .flatten()
            .find(|(_, game)| game["name"].as_str().is_some_and(|name| normalized_title(name) == wanted))
            .map(|(id, _)| id.clone())
            .ok_or("IGDB has no exact match.")?;
        if !id.bytes().all(|c| c.is_ascii_digit()) {
            return Err("Unexpected IGDB id.".into());
        }
        let game = self.json(&format!("{base}/games/{id}.json"), &[])?;
        let image = game["cover"]["url"]
            .as_str()
            .and_then(|url| url.rsplit('/').next())
            .and_then(|file| file.split('.').next())
            .filter(|image| !image.is_empty() && image.bytes().all(|c| c.is_ascii_alphanumeric()))
            .ok_or("IGDB has no cover.")?;
        let url = format!("https://images.igdb.com/igdb/image/upload/t_cover_big_2x/{image}.png");
        self.download(&url).and_then(|bytes| crate::covers::check_png(&bytes))?;
        Ok(url)
    }

    pub fn store_capsule(&self, id: u32) -> Result<Vec<u8>> {
        self.download(&self.portrait_url(id)?)
    }

    fn store_search(&self, term: &str) -> Result<Vec<Value>> {
        let data = self
            .json("https://store.steampowered.com/api/storesearch/", &[("term", term.to_owned()), ("l", "english".into()), ("cc", "US".into())])
            .map_err(|error| format!("Steam Store lookup failed: {error}"))?;
        Ok(data["items"].as_array().cloned().unwrap_or_default())
    }

    pub fn search(&self, term: &str) -> Result<u32> {
        self.store_search(term)?
            .iter()
            .find(|item| item["type"] == "app")
            .and_then(|item| item["id"].as_u64())
            .and_then(|id| u32::try_from(id).ok())
            .ok_or_else(|| format!("No Steam match for {term}.").into())
    }

    pub fn app_meta(&self, id: u32) -> Result<crate::collections::Meta> {
        let data = self.json("https://store.steampowered.com/api/appdetails", &[("appids", id.to_string()), ("l", "english".into())])?;
        let details = &data[id.to_string()]["data"];
        let names = |field: &str| details[field].as_array().into_iter().flatten().filter_map(|item| item["description"].as_str().map(str::to_owned)).collect::<Vec<_>>();
        let mut meta = crate::collections::Meta { kind: details["type"].as_str().unwrap_or_default().to_owned(), genres: names("genres"), categories: names("categories"), tags: Vec::new() };
        let cookie = ("Cookie", "birthtime=0; lastagecheckage=1-0-1990; mature_content=1; wants_mature_content=1".to_owned());
        let page = self
            .web
            .get(&format!("https://store.steampowered.com/app/{id}/"), &[("l", "english".into())], &[cookie])
            .and_then(crate::system::Response::success)
            .map_or_default(|bytes| String::from_utf8_lossy(&bytes).into_owned());
        meta.tags = store_tags(&page);
        Ok(meta)
    }

    pub fn asset_urls(&self, id: u32) -> Result<Vec<(String, String)>> {
        let data = self.store_items(id)?;
        let assets = &data["response"]["store_items"][0]["assets"];
        let format = assets["asset_url_format"].as_str().unwrap_or("");
        let prefix = format!("steam/apps/{id}/");
        let safe = |asset: &str| !asset.contains("..") && asset.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c));
        let mut urls = Vec::new();
        for (field, value) in assets.as_object().into_iter().flatten() {
            let Some(asset) = value.as_str().filter(|asset| safe(asset)) else { continue };
            if field == "community_icon" {
                urls.push((field.clone(), format!("https://cdn.fastly.steamstatic.com/steamcommunity/public/images/apps/{id}/{asset}.jpg")));
            } else if field != "asset_url_format" && format.starts_with(&prefix) {
                urls.push((field.clone(), format!("https://shared.fastly.steamstatic.com/store_item_assets/{}", format.replace(concat!("$", "{FILENAME}"), asset))));
            }
        }
        Ok(urls)
    }

    fn fetch_artwork(&self, id: u32, portrait_only: bool) -> Result<Vec<Art>> {
        let data = self.store_items(id).map_err(|error| format!("Could not retrieve Steam artwork: {error}"))?;
        let item = data["response"]["store_items"].as_array().and_then(|items| items.iter().find(|item| item["appid"] == id)).ok_or("Steam did not return this game’s artwork.")?;
        if item["type"] != 0 {
            return Err("The matching Steam item is not a base game.".into());
        }
        let assets = &item["assets"];
        let format = assets["asset_url_format"].as_str().unwrap_or("");
        let prefix = format!("steam/apps/{id}/");
        let mut images = Vec::new();
        for (field, legacy, suffix) in
            [("library_capsule", "library_600x900.jpg", "p"), ("main_capsule", "header.jpg", ""), ("library_hero", "library_hero.jpg", "_hero"), ("library_logo", "logo.png", "_logo")]
        {
            if portrait_only && suffix != "p" {
                break;
            }
            let legacy_url = format!("https://shared.fastly.steamstatic.com/store_item_assets/{prefix}{legacy}");
            let mut urls = Vec::new();
            if let Some(asset) = assets[field].as_str().filter(|asset| !asset.contains("..") && asset.bytes().all(|c| c.is_ascii_alphanumeric() || b"/._-".contains(&c)))
                && format.starts_with(&prefix)
            {
                urls.push(format!("https://shared.fastly.steamstatic.com/store_item_assets/{}", format.replace(concat!("$", "{FILENAME}"), asset)));
            }
            urls.push(legacy_url);
            for url in urls {
                let Ok(bytes) = self.download(&url) else { continue };
                if bytes.len() < 1024 || bytes.len() > 16 * 1024 * 1024 {
                    continue;
                }
                let ext = if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
                    "png"
                } else if bytes.starts_with(b"\xff\xd8\xff") {
                    "jpg"
                } else {
                    continue;
                };
                if matches!(suffix, "p" | "") && crate::covers::inspect(&bytes).is_err() {
                    continue;
                }
                images.push(Art { suffix: format!("{suffix}.{ext}"), bytes: bytes.clone() });
                break;
            }
        }
        if portrait_only && !images.iter().any(|image| image.suffix.starts_with("p.")) {
            return Err("Steam did not provide a valid portrait.".into());
        }
        Ok(images)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn game_folders_skip_hidden_underscore_and_project_folders() {
        let root = tempfile::tempdir().unwrap();
        for folder in ["Game", "_covers", ".cache", "fit-steam-importer", "web-tool", "Ignored", "Other Game"] {
            fs::create_dir(root.path().join(folder)).unwrap();
        }
        fs::create_dir(root.path().join("fit-steam-importer").join("src-tauri")).unwrap();
        fs::write(root.path().join("web-tool").join("package.json"), "{}").unwrap();
        fs::write(root.path().join("Ignored").join("fit-import-ignore"), "").unwrap();
        fs::write(root.path().join("Game.exe"), "").unwrap();
        let names: Vec<_> = game_folders(root.path()).iter().map(|folder| name(folder)).collect();
        assert_eq!(names, ["Game", "Other Game"]);
    }

    #[test]
    fn architecture_folders_belong_to_the_top_level_game() {
        let root = tempfile::tempdir().unwrap();
        let top = root.path().join("Hades");
        for folder in ["x64", "x86", "_Redist"] {
            fs::create_dir_all(top.join(folder)).unwrap();
        }
        fs::write(top.join("unins000.exe"), "x").unwrap();
        fs::write(top.join("x64").join("Hades.exe"), "x").unwrap();
        fs::write(top.join("x86").join("Hades.exe"), "x").unwrap();
        fs::write(top.join("_Redist").join("dxsetup.exe"), "x").unwrap();
        assert_eq!(install_roots(&top, &[]), vec![top.clone()]);
        let found = candidates(&top);
        assert_eq!(found[0].target, top.join("x64").join("Hades.exe"));
        assert!(found[0].score - found[1].score >= 3);
        for folder in ["Win64", "bin", "Binaries", "Retail", "x86"] {
            assert!(arch_folder(Path::new(folder)));
        }
        assert!(!arch_folder(Path::new("Hades")));
        let shortcut = Shortcut { target: top.join("x64").join("Hades.exe"), ..Shortcut::default() };
        assert_eq!(install_roots(&top, &[shortcut]), vec![top.clone()]);
    }

    #[test]
    fn store_tags_are_read_from_the_tag_modal() {
        let page = r#"x InitAppTagModal( 10, [{"tagid":1,"name":"FPS","count":5},{"tagid":2,"name":"Military"}], [], "x" ) y"#;
        assert_eq!(store_tags(page), vec!["FPS".to_owned(), "Military".to_owned()]);
        assert!(store_tags("no tags").is_empty());
    }

    #[test]
    fn grid_art_prefers_existing_file() {
        let grid = tempfile::tempdir().unwrap();
        assert!(grid_art(grid.path(), "5p").is_none());
        fs::write(grid.path().join("5p.jpg"), "x").unwrap();
        assert_eq!(grid_art(grid.path(), "5p").unwrap(), grid.path().join("5p.jpg"));
    }
}

pub fn normalized_title(title: &str) -> String {
    title.chars().filter(|c| !"™®©".contains(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

#[cfg(test)]
mod title_tests {
    #[test]
    fn titles_ignore_trademarks_case_and_spacing() {
        assert_eq!(super::normalized_title("Battlefield™  6"), "battlefield 6");
        assert_ne!(super::normalized_title("Battlefield 6 Season 2"), "battlefield 6");
    }
}

#[derive(Debug, PartialEq, serde::Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Dropped {
    pub kind: &'static str,
    pub folder: String,
    pub exe: Option<String>,
    pub inside: bool,
}

pub fn dropped(root: &Path, path: &Path) -> Dropped {
    let kind = if path.is_dir() {
        "dir"
    } else if path.is_file() && executable(path) {
        "exe"
    } else if path.exists() {
        "other"
    } else {
        "missing"
    };
    let folder = if kind == "exe" { path.parent().unwrap_or(path).to_owned() } else { path.to_owned() };
    #[cfg(windows)]
    let (top, inside) = {
        let lower = |value: &Path| value.to_string_lossy().replace('/', "\\").trim_end_matches('\\').to_lowercase();
        let (root_text, folder_text) = (lower(root), lower(&folder));
        let inside = !root_text.is_empty() && folder_text.len() > root_text.len() && folder_text.starts_with(&(root_text.clone() + "\\"));
        let top = if inside {
            let rest = &folder.to_string_lossy().replace('/', "\\")[root_text.len() + 1..];
            root.join(rest.split('\\').next().unwrap_or_default())
        } else {
            folder
        };
        (top, inside)
    };
    #[cfg(not(windows))]
    let (top, inside) = match folder.strip_prefix(root).ok().and_then(|path| path.components().next()) {
        Some(std::path::Component::Normal(first)) => (root.join(first), true),
        _ => (folder, false),
    };
    Dropped { kind, folder: top.to_string_lossy().into_owned(), exe: (kind == "exe").then(|| path.to_string_lossy().into_owned()), inside }
}
