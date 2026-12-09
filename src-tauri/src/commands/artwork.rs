use crate::*;
use serde::Serialize;
use std::{fs, path::PathBuf};
use tauri::State;

#[tauri::command]
pub(crate) async fn sgdb_save_key(key: String) -> Result<()> {
    blocking(move || {
        let client = sgdb::Sgdb::new(sgdb::BASE, &key)?;
        client.test()?;
        credentials::save_to(credentials::SGDB, "api-key", key.trim())
    })
    .await
}

#[tauri::command]
pub(crate) async fn sgdb_test() -> Result<String> {
    blocking(|| sgdb::Sgdb::stored()?.test().map(|()| "SteamGridDB accepted the key.".to_owned())).await
}

#[tauri::command]
pub(crate) fn sgdb_remove_key() -> Result<()> {
    credentials::delete_from(credentials::SGDB)
}

#[tauri::command]
pub(crate) async fn sgdb_search(term: String) -> Result<Vec<(u64, String)>> {
    blocking(move || sgdb::Sgdb::stored()?.search(&term)).await
}

pub(crate) fn find_game(state: &Shared, key: &str) -> Result<Game> {
    state.lock().text()?.view.games.iter().find(|game| game.key() == key).cloned().ok_or_else(|| "The game is no longer in the library.".into())
}

pub(crate) fn remember_grid(located: Option<PathBuf>, cached: &mut Option<PathBuf>) -> Option<PathBuf> {
    if let Some(grid) = located {
        *cached = Some(grid);
    }
    cached.clone()
}

pub(crate) fn known_grid(state: &Shared) -> Option<PathBuf> {
    let located = steam::Steam::locate().ok().and_then(|steam| steam_grid(&steam).ok());
    state.lock().ok().and_then(|mut running| remember_grid(located, &mut running.grid))
}

pub fn steam_grid(steam: &steam::Steam) -> Result<PathBuf> {
    Ok(steam.shortcuts.parent().ok_or("Missing Steam config folder.")?.join("grid"))
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ArtworkOptions {
    candidates: Vec<artwork::Candidate>,
    current: Option<String>,
    matched: Option<String>,
    sgdb_game: Option<u64>,
    position: Option<String>,
    target: Option<u32>,
}

#[tauri::command]
pub(crate) async fn artwork_options(key: String, kind: artwork::Kind, source: String, filters: Option<sgdb::Filters>, sgdb_game: Option<u64>, state: State<'_, Shared>) -> Result<ArtworkOptions> {
    let game = find_game(&state, &key)?;
    let shared = state.inner().clone();
    blocking(move || {
        let steam = steam::Steam::locate().ok();
        let grid = known_grid(&shared);
        let target = artwork::grid_id(&game);
        let current = grid.as_ref().zip(target).and_then(|(grid, id)| artwork::current(grid, id, kind)).and_then(|file| fs::read(file).ok()).and_then(|bytes| catalog::thumbnail(&bytes));
        let position = grid.as_ref().zip(target).and_then(|(grid, id)| artwork::read_position(grid, id));
        let catalog = catalog::Catalog::new()?;
        let store = artwork::store_id(&game).or_else(|| catalog.search(&game.name).ok());
        if source == "steamgriddb" {
            let client = sgdb::Sgdb::stored()?;
            let (id, name) = match sgdb_game {
                Some(id) => (id, game.name.clone()),
                None => client.game(store, &game.name)?,
            };
            let filters = filters.unwrap_or_else(sgdb::Filters::from_settings);
            return Ok(ArtworkOptions { candidates: client.assets(id, kind, &filters)?, current, matched: Some(name), sgdb_game: Some(id), position, target });
        }
        let candidates = store.map_or_default(|id| artwork::steam_candidates(steam.as_ref(), &catalog, id, kind));
        Ok(ArtworkOptions { candidates, current, matched: store.map(|id| format!("Steam app {id}")), sgdb_game: None, position, target })
    })
    .await
}

pub(crate) fn change_artwork(shared: &Shared, key: &str, kind: artwork::Kind, bytes: Option<Vec<u8>>, from: &str) -> Result<String> {
    let game = find_game(shared, key)?;
    let id = artwork::grid_id(&game).ok_or("Add this game to Steam first. Steam artwork belongs to a Steam game or shortcut.")?;
    let steam = steam::Steam::locate()?;
    let grid = steam_grid(&steam)?;
    if let Ok(mut running) = shared.lock() {
        running.grid = Some(grid.clone());
    }
    let mut notes = Vec::new();
    let (title, detail, png) = if let Some(bytes) = &bytes {
        let file = artwork::write(&grid, id, kind, bytes)?;
        (format!("{} changed", kind.label()), format!("From {from}. Saved {}.", file.display()), Some(bytes.clone()))
    } else {
        let catalog = catalog::Catalog::new().ok();
        let store = artwork::store_id(&game).or_else(|| catalog.as_ref().and_then(|catalog| catalog.search(&game.name).ok()));
        let imported = if game.app_id.is_none() {
            catalog
                .as_ref()
                .zip(store)
                .and_then(|(catalog, store)| catalog.artwork(store, &game.name).ok())
                .and_then(|images| images.into_iter().find(|image| image.suffix.split_once('.').is_some_and(|(suffix, _)| suffix == kind.suffix())))
                .map(|image| image.bytes)
        } else {
            None
        };
        let removed = artwork::reset(&grid, id, kind)?;
        let detail = match &imported {
            Some(bytes) => format!("Restored the Steam store artwork Fit imported: {}.", artwork::write(&grid, id, kind, bytes)?.display()),
            None => format!("Removed {removed} custom file(s) from {}.", grid.display()),
        };
        let default = (kind == artwork::Kind::Capsule).then(|| covers::steam_cover(Some(&steam), catalog.as_ref()?, store?, &game.name).ok().map(|chosen| chosen.png)).flatten();
        (format!("{} reset to default", kind.label()), detail, default.or(imported))
    };
    if kind == artwork::Kind::Capsule
        && let Some(bytes) = &png
    {
        if let Ok(mut running) = shared.lock()
            && let Some(row) = running.view.games.iter_mut().find(|row| row.key() == key)
        {
            row.cover = catalog::thumbnail(bytes).or(row.cover.take());
        }
        if settings::current().artwork_to_vibepollo && game.vibepollo.is_some() {
            let root = shared.lock().ok().and_then(|running| running.root.clone()).unwrap_or_else(|| PathBuf::from(settings::current().games_folder));
            notes.push(match vibepollo::set_cover(&game, bytes, &root) {
                Ok(note) => note,
                Err(error) => format!("Vibepollo cover not changed: {error}"),
            });
        }
    }
    if steam.running().unwrap_or(false) {
        let restarted = settings::current().restart_idle_steam && steam.stop_idle().and_then(|()| steam.restart()).is_ok();
        notes.push(if restarted { "Steam restarted to show the change." } else { "Steam shows the change after it restarts." }.into());
    }
    event(shared, "artwork", Some(&game), title, format!("{detail}\n{}", notes.join("\n")).trim().to_owned());
    Ok(notes.join(" "))
}

#[tauri::command]
pub(crate) async fn artwork_apply(key: String, kind: artwork::Kind, url: String, from: String, state: State<'_, Shared>) -> Result<String> {
    let shared = state.inner().clone();
    blocking(move || {
        let steam = steam::Steam::locate().ok();
        let bytes = artwork::fetch(&catalog::Catalog::new()?, steam.as_ref(), &url)?;
        change_artwork(&shared, &key, kind, Some(bytes), &from)
    })
    .await
}

#[tauri::command]
pub(crate) async fn artwork_apply_file(key: String, kind: artwork::Kind, path: PathBuf, state: State<'_, Shared>) -> Result<String> {
    let shared = state.inner().clone();
    blocking(move || {
        let bytes = fs::read(&path).text()?;
        change_artwork(&shared, &key, kind, Some(bytes), &path.display().to_string())
    })
    .await
}

#[tauri::command]
pub(crate) async fn artwork_reset(key: String, kind: artwork::Kind, state: State<'_, Shared>) -> Result<String> {
    let shared = state.inner().clone();
    blocking(move || change_artwork(&shared, &key, kind, None, "")).await
}

#[tauri::command]
pub(crate) fn artwork_set_logo_position(key: String, position: String, state: State<'_, Shared>) -> Result<()> {
    let game = find_game(&state, &key)?;
    let id = artwork::grid_id(&game).ok_or("Add this game to Steam first.")?;
    let steam = steam::Steam::locate()?;
    artwork::logo_position(&steam_grid(&steam)?, id, &position, 50.0, 50.0)?;
    event(&state, "artwork", Some(&game), "Logo position changed", position);
    Ok(())
}

/// This area's commands, routed here by their name prefix (see `commands::handler`).
pub(crate) fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![sgdb_save_key, sgdb_test, sgdb_remove_key, sgdb_search, artwork_options, artwork_apply, artwork_apply_file, artwork_reset, artwork_set_logo_position]
}
