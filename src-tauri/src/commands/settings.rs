use crate::*;
use serde::Serialize;
use std::path::{Path, PathBuf};
use tauri::State;

#[tauri::command]
pub(crate) fn get_settings() -> settings::Settings { settings::current() }

#[tauri::command]
pub(crate) fn save_settings(settings: settings::Settings, state: State<'_, Shared>) -> Result<settings::Settings> {
    let dir = state.lock().text()?.data_dir.clone().ok_or("The app data folder is not ready.")?;
    settings::save(&dir, settings)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SteamInfo { path: String, account: String, shortcuts: String, running: bool }

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Integrations { steam: Option<SteamInfo>, steam_error: Option<String>, vibepollo_url: &'static str, vibepollo_user: Option<String>, sgdb_key: bool }

#[tauri::command]
pub(crate) fn integrations() -> Integrations {
    let (steam, steam_error) = match steam::Steam::locate() {
        Ok(steam) => {
            let account = steam.shortcuts.parent().and_then(Path::parent).and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()).unwrap_or_default();
            (Some(SteamInfo { path: steam.root.display().to_string(), account, shortcuts: steam.shortcuts.display().to_string(), running: steam.running().unwrap_or(false) }), None)
        }
        Err(error) => (None, Some(error)),
    };
    Integrations { steam, steam_error, vibepollo_url: vibepollo::Api::BASE, vibepollo_user: credentials::load().map(|(user, _)| user), sgdb_key: credentials::load_from(credentials::SGDB).is_some() }
}

#[tauri::command]
pub(crate) async fn restart_steam(state: State<'_, Shared>) -> Result<()> {
    if state.lock().text()?.view.busy { return Err("Wait for the current operation to finish.".into()); }
    let shared = state.inner().clone();
    blocking(move || {
        let steam = steam::Steam::locate()?;
        if steam.running()? { steam.stop_idle()?; }
        steam.restart()?;
        event(&shared, "info", None, "Restarted Steam", "Requested from Settings.");
        Ok(())
    }).await
}

#[tauri::command]
pub(crate) fn open_location(kind: String, state: State<'_, Shared>) -> Result<()> {
    let (dir, root) = {
        let running = state.lock().text()?;
        (running.data_dir.clone().ok_or("The app data folder is not ready.")?, running.root.clone().unwrap_or_else(|| PathBuf::from(settings::current().games_folder)))
    };
    let (program, path) = match kind.as_str() {
        "covers" => ("explorer.exe", root.join("_covers")),
        "games" => ("explorer.exe", root),
        "data" => ("explorer.exe", dir),
        "log" => ("notepad.exe", dir.join("debug.log")),
        "readme" => {
            let file = dir.join("README.md");
            system::write_bytes(&file, include_str!("../../../README.md")).text()?;
            ("notepad.exe", file)
        }
        _ => return Err("Unknown location.".into()),
    };
    if !path.exists() { return Err(format!("{} does not exist yet.", path.display())); }
    std::process::Command::new(program).arg(path).spawn().map(|_| ()).text()
}

