use crate::{Game, Result, Shared, Text, system::Request};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const WINDOW_SECONDS: u64 = 8;

#[derive(Default, Clone)]
pub struct SteamFiles {
    pub vdf: PathBuf,
    pub before: Vec<u8>,
    pub after: Option<Vec<u8>>,
    pub art: Vec<(PathBuf, Vec<u8>)>,
}

#[derive(Default, Clone)]
pub struct Stash {
    pub id: u64,
    pub created: u64,
    pub steam: Option<SteamFiles>,
    pub apps: Vec<Value>,
}

impl Stash {
    pub fn is_empty(&self) -> bool {
        self.steam.is_none() && self.apps.is_empty()
    }
}

pub fn art_files(grid: &Path, games: &[Game]) -> Vec<PathBuf> {
    let mut files = Vec::new();
    for game in games {
        let Some(id) = game.shortcut_id else { continue };
        files.push(grid.join(format!("{id}.json")));
        for suffix in ["p", "", "_hero", "_logo", "_icon"] {
            for ext in ["png", "jpg", "jpeg", "webp"] {
                files.push(grid.join(format!("{id}{suffix}.{ext}")));
            }
        }
    }
    files.into_iter().filter(|file| file.is_file()).collect()
}

pub fn capture_steam(vdf: &Path, games: &[Game]) -> Result<SteamFiles> {
    let before = fs::read(vdf).text()?;
    let art = vdf.parent().map_or_default(|config| art_files(&config.join("grid"), games)).into_iter().filter_map(|file| fs::read(&file).ok().map(|bytes| (file, bytes))).collect();
    Ok(SteamFiles { vdf: vdf.to_owned(), before, after: None, art })
}

pub fn restore_steam(files: &SteamFiles) -> Result<()> {
    let current = fs::read(&files.vdf).text()?;
    if files.after.as_ref() != Some(&current) {
        return Err("Steam's game list changed since the removal, so it was not put back. Add the game to Steam again instead.".into());
    }
    crate::system::write_bytes(&files.vdf, files.before.clone()).text()?;
    for (file, bytes) in &files.art {
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).text()?;
        }
        crate::system::write_bytes(file, bytes.clone()).text()?;
    }
    Ok(())
}

pub fn restore_apps(api: &mut dyn Request, apps: &[Value]) -> Result<usize> {
    let existing = crate::vibepollo::apps(api)?;
    let known: Vec<&str> = existing["apps"].as_array().into_iter().flatten().filter_map(|app| app["uuid"].as_str()).collect();
    let mut restored = 0;
    for app in apps {
        if app["uuid"].as_str().is_some_and(|uuid| known.contains(&uuid)) {
            continue;
        }
        let mut entry = app.clone();
        entry["index"] = json!(-1);
        api.request("POST", "/api/apps", Some(&entry))?;
        restored += 1;
    }
    Ok(restored)
}

pub fn begin(state: &Shared) {
    if let Ok(mut running) = state.lock() {
        running.stash = Stash::default();
        running.view.undo = None;
    }
}

pub fn keep_steam(state: &Shared, files: SteamFiles) {
    if let Ok(mut running) = state.lock() {
        running.stash.steam = Some(files);
    }
}

pub fn keep_app(state: &Shared, app: Value) {
    if let Ok(mut running) = state.lock() {
        running.stash.apps.push(app);
    }
}

pub fn finish(state: &Shared) {
    if let Ok(mut running) = state.lock() {
        if running.stash.is_empty() {
            return;
        }
        let now = crate::now();
        running.stash.id = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(now, |time| time.as_millis() as u64);
        running.stash.created = now;
        running.view.undo = Some(running.stash.id);
    }
}

pub fn take(state: &Shared, id: u64) -> Result<Stash> {
    let mut running = state.lock().text()?;
    if running.stash.id != id || running.stash.is_empty() {
        return Err("There is nothing to undo any more.".into());
    }
    if crate::now().saturating_sub(running.stash.created) > WINDOW_SECONDS + 30 {
        return Err("It is too late to undo that.".into());
    }
    running.view.undo = None;
    Ok(std::mem::take(&mut running.stash))
}
