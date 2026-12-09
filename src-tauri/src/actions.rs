use crate::{catalog, event, log, steam::{Steam, ShortcutEdit}, Game, Result, Shared};
use serde_json::{Map, Value};
use std::{fs, io::{ErrorKind, Write}, path::{Path, PathBuf}, process::Command};
use tauri::{Manager, State};

#[tauri::command]
pub fn record_activity(message: String, state: State<'_, Shared>) {
    event(&state, "error", None, "Action failed", message);
}

fn lookup(state: &Shared, folder: &Path, target: &Path, shortcut_id: Option<u32>) -> Result<Game> {
    state.lock().map_err(|e| e.to_string())?.view.games.iter()
        .find(|game| game.folder == folder && game.target == target && game.shortcut_id == shortcut_id)
        .cloned().ok_or_else(|| "The collection changed. Select the game again.".into())
}

#[tauri::command]
pub fn open_folder(folder: PathBuf, target: PathBuf, shortcut_id: Option<u32>, state: State<'_, Shared>) -> Result<()> {
    let game = lookup(&state, &folder, &target, shortcut_id)?;
    let directory = game.target.parent().filter(|p| p.is_dir()).unwrap_or(&game.folder);
    if !directory.is_dir() { return Err("The game folder no longer exists.".into()); }
    Command::new("explorer.exe").arg(directory).spawn().map_err(|e| e.to_string())?;
    log(&state, format!("Opened in File Explorer · {}\n{}", game.name, directory.display()));
    Ok(())
}

fn write_override(folder: &Path, field: &str, value: &str) -> Result<()> {
    let file = folder.join("fit-import.json");
    let mut settings: Map<String, Value> = match fs::read(&file) {
        Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| format!("Could not read fit-import.json: {e}"))?,
        Err(e) if e.kind() == ErrorKind::NotFound => Map::new(),
        Err(e) => return Err(e.to_string()),
    };
    settings.insert(field.into(), Value::String(value.to_owned()));
    let mut temp = tempfile::NamedTempFile::new_in(folder).map_err(|e| e.to_string())?;
    serde_json::to_writer_pretty(&mut temp, &settings).map_err(|e| e.to_string())?;
    temp.write_all(b"\n").and_then(|_| temp.as_file().sync_all()).map_err(|e| e.to_string())?;
    temp.persist(&file).map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn edit_steam(restart: bool, state: &Shared, edit: impl FnOnce(&Steam) -> Result<()>) -> Result<()> {
    let steam = Steam::locate()?;
    if state.lock().map_err(|e| e.to_string())?.steam_vdf.as_ref() != Some(&steam.shortcuts) {
        return Err("The Steam account changed. Scan the folder again.".into());
    }
    let running = steam.running()?;
    if running {
        if !restart { return Err("Exit Steam or enable Restart idle Steam before changing this shortcut.".into()); }
        log(state, "Closing idle Steam to update the shortcut…");
        steam.stop_idle()?;
    }
    let result = edit(&steam);
    if running { steam.restart()?; log(state, "Restarted Steam."); }
    result
}

fn change_launcher(game: &Game, selected: &Path, restart: bool, state: &Shared) -> Result<()> {
    let folder = game.folder.canonicalize().map_err(|e| e.to_string())?;
    let selected = selected.canonicalize().map_err(|e| e.to_string())?;
    let relative = selected.strip_prefix(&folder).map_err(|_| "Choose an executable inside this game's folder.")?;
    if !selected.is_file() || !catalog::executable(&selected) { return Err("Choose a game executable (.exe).".into()); }
    let path = game.folder.join(relative);
    if path == game.target { return Ok(()); }
    if game.shortcut_id.is_some() {
        edit_steam(restart, state, |steam| steam.edit_shortcut(game, ShortcutEdit::Target(&path)))?;
        event(state, "info", Some(game), "Changed the Steam launcher", path.display().to_string());
    } else {
        write_override(&game.folder, "executable", &relative.to_string_lossy())?;
        event(state, "info", Some(game), "Changed the launcher", path.display().to_string());
    }
    Ok(())
}

#[tauri::command]
pub async fn select_executable(folder: PathBuf, target: PathBuf, shortcut_id: Option<u32>, selected: PathBuf, restart: bool, state: State<'_, Shared>) -> Result<()> {
    with_game_edit(state.inner().clone(), folder, target, shortcut_id, move |game, shared| change_launcher(game, &selected, restart, shared)).await
}


async fn with_game_edit<F, T: Send + 'static>(shared: Shared, folder: PathBuf, target: PathBuf, shortcut_id: Option<u32>, operation: F) -> Result<T>
where F: FnOnce(&Game, &Shared) -> Result<T> + Send + 'static {
    let game = lookup(&shared, &folder, &target, shortcut_id)?;
    {
        let mut running = shared.lock().map_err(|e| e.to_string())?;
        if running.view.busy { return Err("Wait for the current operation to finish.".into()); }
        running.view.busy = true;
    }
    let job_state = shared.clone();
    let result = tauri::async_runtime::spawn_blocking(move || operation(&game, &job_state))
        .await.map_err(|e| e.to_string()).and_then(|result| result);
    shared.lock().map_err(|e| e.to_string())?.view.busy = false;
    result
}

#[tauri::command]
pub async fn rename_game(folder: PathBuf, target: PathBuf, shortcut_id: Option<u32>, name: String, restart: bool, state: State<'_, Shared>) -> Result<()> {
    let name = name.trim().to_owned();
    if name.is_empty() || name.chars().count() > 200 || name.chars().any(char::is_control) { return Err("Enter a game name of 1–200 characters.".into()); }
    with_game_edit(state.inner().clone(), folder, target, shortcut_id, move |game, shared| {
        if name == game.name { return Ok(()); }
        if game.shortcut_id.is_some() { edit_steam(restart, shared, |steam| steam.edit_shortcut(game, ShortcutEdit::Name(&name)))?; }
        else { write_override(&game.folder, "displayName", &name)?; }
        event(shared, "info", Some(game), format!("Renamed to {name}"), String::new());
        Ok(())
    }).await
}

pub fn remove_shortcuts(games: &[Game], restart: bool, state: &Shared) -> Result<()> {
    if games.iter().any(|game| game.shortcut_id.is_none() || game.app_id.is_some()) { return Err("Only Fit shortcuts can be removed from Steam.".into()); }
    let mut removed = Vec::new();
    let result = edit_steam(restart, state, |steam| {
        let mut files = crate::undo::capture_steam(&steam.shortcuts, games)?;
        for game in games {
            steam.remove_shortcut(game)?;
            removed.push(game.clone());
        }
        files.after = std::fs::read(&steam.shortcuts).ok();
        crate::undo::keep_steam(state, files);
        Ok(())
    });
    for game in &removed { event(state, "steam-removed", Some(game), "Removed from Steam", "The shortcut and its artwork were deleted."); }
    result
}
#[derive(Default, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MenuState { can_test: bool, user_admin: bool, machine_admin: bool }

#[tauri::command]
pub fn menu_state(folder: PathBuf, target: PathBuf, shortcut_id: Option<u32>, app: tauri::AppHandle, state: State<'_, Shared>) -> Result<MenuState> {
    let game = lookup(&state, &folder, &target, shortcut_id)?;
    if !target.is_file() || !target.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) { return Ok(MenuState::default()); }
    let (user_admin, machine_admin) = crate::compatibility::admin_flags(&target)?;
    let file = app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("launch-tests.json");
    let tested = crate::history::History::load(&file)?.passed(&game);
    let can_test = !tested && !user_admin && !machine_admin && game.cwd.is_dir() && !game.steam_options.as_deref().is_some_and(|s| s.to_ascii_lowercase().contains("%command%"));
    Ok(MenuState { can_test, user_admin, machine_admin })
}

#[tauri::command]
pub async fn test_game(folder: PathBuf, target: PathBuf, shortcut_id: Option<u32>, app: tauri::AppHandle, state: State<'_, Shared>) -> Result<()> {
    let file = app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("launch-tests.json");
    with_game_edit(state.inner().clone(), folder, target, shortcut_id, move |selected, shared| {
        let mut game = selected.clone();
        let mut history = crate::history::History::load(&file)?;
        log(shared, format!("Testing one game · {}\n{}", game.name, game.target.display()));
        let result = crate::confirmed_test(&mut game, &mut history, shared);
        game.status = if game.shortcut_id.is_some() { "In Steam" } else if result.is_ok() && game.store_id.is_some() { "Ready to add" } else { "Needs review" }.into();
        game.note = match &result { Err(reason) => reason.clone(), Ok(()) if game.store_id.is_none() && game.shortcut_id.is_none() => selected.note.clone(), Ok(()) => "Main menu confirmed".into() };
        crate::update(shared, game);
        result
    }).await
}

#[tauri::command]
pub async fn remove_admin_flag(folder: PathBuf, target: PathBuf, shortcut_id: Option<u32>, state: State<'_, Shared>) -> Result<String> {
    with_game_edit(state.inner().clone(), folder, target, shortcut_id, |game, shared| {
        let message = crate::compatibility::clear_user_flag(&game.target)?;
        if game.note.starts_with("Run as administrator is enabled") && crate::compatibility::check(&game.target).is_ok() {
            let mut refreshed = game.clone();
            refreshed.note.clear();
            if refreshed.shortcut_id.is_none() && refreshed.store_id.is_some() { refreshed.status = "Ready to test".into(); }
            crate::update(shared, refreshed);
        }
        event(shared, "info", Some(game), "Administrator setting", message.clone());
        Ok(message)
    }).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn launcher_override_preserves_other_settings() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("fit-import.json");
        fs::write(&file, r#"{"storeId":42,"args":["-dx12"],"custom":true}"#).unwrap();
        write_override(folder.path(), "executable", "other.exe").unwrap();
        let saved: Value = serde_json::from_slice(&fs::read(file).unwrap()).unwrap();
        assert_eq!(saved, serde_json::json!({"executable":"other.exe","storeId":42,"args":["-dx12"],"custom":true}));
    }
}
