use crate::*;
use serde::Serialize;
use std::{fs, path::{Path, PathBuf}, thread};
use tauri::{Manager, State};

#[derive(Serialize)]
pub(crate) struct HeaderArtwork { banner: Option<String>, logo: Option<String> }

pub(crate) fn data_url(path: PathBuf) -> Option<String> {
    use base64::{engine::general_purpose::STANDARD, Engine};
    use std::io::Read;
    let mime = if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("png")) { "png" } else { "jpeg" };
    let mut bytes = Vec::new();
    fs::File::open(path).ok()?.take(8_388_609).read_to_end(&mut bytes).ok()?;
    (bytes.len() <= 8_388_608).then(|| format!("data:image/{mime};base64,{}", STANDARD.encode(bytes)))
}

#[tauri::command]
pub(crate) fn hero_art(id: Option<u32>, app_id: Option<u32>, state: State<'_, Shared>) -> Option<HeaderArtwork> {
    if let Some(app_id) = app_id {
        if !state.lock().ok()?.view.games.iter().any(|game| game.app_id == Some(app_id)) { return None; }
        let steam = steam::Steam::locate().ok()?;
        return Some(HeaderArtwork {
            banner: steam.library_asset(app_id, &["library_hero.jpg"]).and_then(data_url),
            logo: steam.library_asset(app_id, &["logo.png"]).and_then(data_url),
        });
    }
    let id = id?;
    let grid = {
        let state = state.lock().ok()?;
        if !state.view.games.iter().any(|game| game.shortcut_id == Some(id)) { return None; }
        state.steam_vdf.as_ref()?.parent()?.join("grid")
    };
    let art = |kind: &str| catalog::grid_art(&grid, &format!("{id}_{kind}")).and_then(data_url);
    Some(HeaderArtwork { banner: art("hero"), logo: art("logo") })
}

#[tauri::command]
pub(crate) fn snapshot(state: State<'_, Shared>, live: State<'_, live::Live>) -> Result<Snapshot> {
    let mut differ = live.lock().text()?;
    let mut view = live::view(&*state.lock().text()?);
    differ.prime(&mut view);
    Ok(view)
}

#[tauri::command]
pub(crate) fn begin_job(root: String, action: String, restart: bool, state: State<'_, Shared>, app: tauri::AppHandle) -> Result<()> {
    let root = PathBuf::from(root.trim());
    if !root.is_absolute() || !root.is_dir() { return Err("Choose an existing games folder.".into()); }
    if !matches!(action.as_str(), "scan" | "import") { return Err("Unknown importer action.".into()); }
    let history_path = app.path().app_local_data_dir().text()?.join("launch-tests.json");
    start_job(state.inner().clone(), root, action, restart, history_path)
}

pub(crate) fn start_job(shared: Shared, root: PathBuf, action: String, restart: bool, history_path: PathBuf) -> Result<()> {
    {
        let mut state = shared.lock().text()?;
        if state.view.busy { return Err("The importer is already running.".into()); }
        state.view.busy = true;
        state.view.outcome = None;
    }
    log(&shared, match action.as_str() {
        "import" => "Checking launchers and artwork before adding games…",
        _ => "Scanning games and Steam…",
    });
    let backend = Backend::real()?;
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        let outcome = match run_job(&backend, root, &action, restart, None, history_path, &shared) {
            Ok(outcome) => outcome,
            Err(error) => { event(&shared, "error", None, "Scan or import stopped", error); 1 },
        };
        if let Ok(mut state) = shared.lock() {
            state.view.busy = false;
            state.view.outcome = Some(outcome);
            state.view.prompt = None;
            state.answer = None;
        }
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn bulk_job(add: bool, target: bulk::Target, keys: Vec<String>, restart: bool, state: State<'_, Shared>, app: tauri::AppHandle) -> Result<()> {
    let history_path = app.path().app_local_data_dir().text()?.join("launch-tests.json");
    let shared = state.inner().clone();
    let backend = Backend::real()?;
    let (root, plan) = {
        let mut running = shared.lock().text()?;
        if running.view.busy { return Err("Wait for the current operation to finish.".into()); }
        let root = running.root.clone().ok_or("Scan the games folder first.")?;
        let plan = bulk::plan(&running.view.games, &keys, add, target);
        if plan.total() == 0 { return Err(bulk::nothing_to_do(add, target)); }
        if !plan.vibepollo.is_empty() && !backend.vibepollo.signed_in() { return Err(vibepollo::SIGN_IN.into()); }
        running.view.busy = true;
        running.view.outcome = None;
        (root, plan)
    };
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        if !add { undo::begin(&shared); }
        let failed = apply_plan(&backend, &root, &plan, add, restart, &history_path, &shared);
        if !add { undo::finish(&shared); }
        if let Ok(mut state) = shared.lock() {
            state.view.busy = false;
            state.view.progress = None;
            state.view.outcome = Some(i32::from(failed));
            state.view.prompt = None;
            state.answer = None;
        }
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn clear_activity(state: State<'_, Shared>) -> Result<()> {
    let mut running = state.lock().text()?;
    running.view.log.clear();
    if let Some(dir) = &running.data_dir { activity::save(&dir.join("activity.json"), &[])?; }
    Ok(())
}

#[tauri::command]
pub(crate) fn open_debug_log(state: State<'_, Shared>) -> Result<()> {
    let file = state.lock().text()?.data_dir.clone().ok_or("No log yet.")?.join("debug.log");
    if !file.is_file() { return Err("No details have been logged yet.".into()); }
    std::process::Command::new("notepad.exe").arg(file).spawn().map(|_| ()).text()
}

#[tauri::command]
pub(crate) fn answer_prompt(answer: bool, state: State<'_, Shared>) -> Result<()> {
    let mut state = state.lock().text()?;
    let sender = state.answer.take().ok_or("There is no active confirmation.")?;
    sender.send(answer).map_err(|_| "The launch test has ended.".to_owned())?;
    state.view.prompt = None;
    Ok(())
}

pub(crate) fn stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let metadata = fs::metadata(path).ok()?;
    Some((metadata.len(), metadata.modified().ok()?))
}


#[tauri::command]
pub(crate) fn undo_removal(id: u64, restart: bool, state: State<'_, Shared>, app: tauri::AppHandle) -> Result<()> {
    let shared = state.inner().clone();
    let history_path = app.path().app_local_data_dir().text()?.join("launch-tests.json");
    let backend = Backend::real()?;
    let root = {
        let mut running = shared.lock().text()?;
        if running.view.busy { return Err("Wait for the current operation to finish.".into()); }
        running.view.busy = true;
        running.view.outcome = None;
        running.root.clone()
    };
    let stash = match undo::take(&shared, id) {
        Ok(stash) => stash,
        Err(error) => {
            if let Ok(mut running) = shared.lock() { running.view.busy = false; }
            return Err(error);
        }
    };
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        set_progress(&shared, "Putting it back", None, 0, 2);
        let mut failed = false;
        if let Some(files) = &stash.steam {
            match actions::edit_steam(restart, &shared, |_| undo::restore_steam(files)) {
                Ok(()) => event(&shared, "steam-added", None, "Put back in Steam", "The game list and artwork were restored exactly as before."),
                Err(error) => { failed = true; event(&shared, "error", None, "Steam was not changed", error); }
            }
        }
        if !stash.apps.is_empty() {
            match backend.vibepollo.connect().and_then(|mut api| undo::restore_apps(api.as_mut(), &stash.apps)) {
                Ok(count) => event(&shared, "vibepollo-added", None, "Streaming put back", format!("{count} Vibepollo app(s) restored with their original settings.")),
                Err(error) => { failed = true; event(&shared, "error", None, "Vibepollo was not changed", error); }
            }
        }
        set_progress(&shared, "Refreshing library", None, 1, 2);
        if let Some(root) = root {
            if let Err(error) = run_job(&backend, root, "scan", restart, None, history_path, &shared) { event(&shared, "error", None, "Scan stopped", error); }
        }
        if let Ok(mut state) = shared.lock() {
            state.view.busy = false;
            state.view.progress = None;
            state.view.outcome = Some(i32::from(failed));
        }
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn inspect_drop(path: Option<String>, name: Option<String>) -> Result<catalog::Dropped> {
    let root = PathBuf::from(settings::current().games_folder);
    let path = match (path, name) {
        (Some(path), _) => PathBuf::from(path),
        (None, Some(name)) if !name.is_empty() && !name.contains(['\\', '/']) && name != ".." => root.join(name),
        _ => return Err("Drop a game folder or its .exe.".into()),
    };
    Ok(catalog::dropped(&root, &path))
}
