use crate::*;
use std::{
    path::{Path, PathBuf},
    thread,
};
use tauri::{Manager, State};

fn memberships(dir: Option<&Path>, key: &str) -> Vec<String> {
    let Some(dir) = dir else { return Vec::new() };
    let store: collections::Store = collections::load(&dir.join("collections.json"));
    store.collections.iter().filter(|collection| collection.games.iter().any(|game| game == key)).map(|collection| collection.name.clone()).collect()
}

pub fn uninstall_context(backend: &Backend, game: &Game, dir: Option<&Path>, deck_keys: &std::collections::BTreeSet<String>) -> (Option<PathBuf>, Vec<String>, bool) {
    let grid = backend.steam.locate().ok().and_then(|steam| steam_grid(&steam).ok());
    let on_deck = settings::current().deck_enabled && on_deck(deck_keys, &game.key());
    (grid, memberships(dir, &game.key()), on_deck)
}

pub fn uninstall_plan(backend: &Backend, game: &Game, root: &Path, dir: Option<&Path>, deck_keys: &std::collections::BTreeSet<String>, places: &uninstall::Places) -> Result<uninstall::Plan> {
    let (grid, collections, on_deck) = uninstall_context(backend, game, dir, deck_keys);
    uninstall::plan(game, &uninstall::Context { root, grid: grid.as_deref(), collections, on_deck, places })
}

pub fn forget_game(game: &Game, dir: Option<&Path>) -> Result<Vec<String>> {
    let key = game.key();
    let mut lines = Vec::new();
    let Some(dir) = dir else { return Ok(lines) };
    let file = dir.join("collections.json");
    let mut store: collections::Store = collections::load(&file);
    let mut changed = Vec::new();
    for collection in &mut store.collections {
        let before = collection.games.len();
        collection.games.retain(|item| item != &key);
        if collection.games.len() != before {
            changed.push(collection.name.clone());
        }
    }
    if !changed.is_empty() {
        collections::save(&file, &store)?;
        lines.push(format!("Removed from {}", changed.join(", ")));
    }
    history::History::load(&dir.join("launch-tests.json"))?.invalidate(game)?;
    lines.push("Forgot the launch test".into());
    let meta_file = dir.join("meta.json");
    let mut meta: collections::MetaCache = collections::load(&meta_file);
    if meta.names.remove(&game.name).is_some() {
        collections::save(&meta_file, &meta)?;
        lines.push("Removed the name cache entry".into());
    }
    let current = settings::current();
    if current.deck_excluded_games.contains(&key) {
        let mut next = current;
        next.deck_excluded_games.retain(|item| item != &key);
        settings::save(dir, next)?;
        lines.push("Removed the Deck exclusion".into());
    }
    Ok(lines)
}

fn deck_now(backend: &Backend, games: &[Game], root: &Path, dir: Option<&Path>) -> Result<String> {
    let settings = settings::current();
    let reachable = backend.deck.connect(&settings.deck_user, &settings.deck_host).and_then(|files| files.shell("true").map(|_| files));
    let Ok(files) = reachable else { return Ok("Deck not reachable; the next Deck sync removes it".into()) };
    let plan = deck_plan(backend, games, root, dir, false, |_, _, _| {})?;
    let report = deck::sync(files.as_ref(), &plan.wanted, &plan.config, now())?;
    Ok(format!("Removed from the Deck now ({} shortcut(s) removed)", report.removed))
}

#[tauri::command]
pub(crate) async fn uninstall_preview(key: String, state: State<'_, Shared>) -> Result<uninstall::Plan> {
    let shared = state.inner().clone();
    blocking(move || {
        let game = find_game(&shared, &key)?;
        let (root, dir, deck_keys) = {
            let running = shared.lock().text()?;
            (running.root.clone().ok_or("Scan the games folder first.")?, running.data_dir.clone(), running.deck.clone())
        };
        uninstall_plan(&Backend::real()?, &game, &root, dir.as_deref(), &deck_keys, &uninstall::Places::real())
    })
    .await
}

#[tauri::command]
pub(crate) fn uninstall_game(key: String, leftovers: Vec<PathBuf>, state: State<'_, Shared>, app: tauri::AppHandle) -> Result<()> {
    let backend = Backend::real()?;
    let shared = state.inner().clone();
    let game = find_game(&shared, &key)?;
    if game.app_id.is_some() {
        return Err("Steam games are uninstalled from Steam itself.".into());
    }
    let history_path = app.path().app_local_data_dir().text()?.join("launch-tests.json");
    let active = steps::Active::claim()?;
    let (games, root, dir, deck_keys) = {
        let mut running = shared.lock().text()?;
        if running.view.busy {
            return Err(crate::AppError::busy());
        }
        running.view.busy = true;
        running.view.outcome = None;
        (running.view.games.clone(), running.root.clone().ok_or("Scan the games folder first.")?, running.data_dir.clone(), running.deck.clone())
    };
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        let _active = active;
        set_progress(&shared, "Uninstalling", Some(&game), 0, 1);
        let sink = TauriSink::on(app, "uninstall-run");
        let mut tracker = steps::Tracker::new("uninstall", &game.name, &steps::StepId::UNINSTALL, &sink, Some(steps::cancel_flag()));
        let places = uninstall::Places::real();
        let settings = settings::current();
        let others: Vec<Game> = games.iter().filter(|item| item.key() != key).cloned().collect();
        let result = (|| {
            let (grid, collections, on_deck) = uninstall_context(&backend, &game, dir.as_deref(), &deck_keys);
            let context = uninstall::Context { root: &root, grid: grid.as_deref(), collections, on_deck, places: &places };
            let plan = uninstall::plan(&game, &context)?;
            let remove_steam = |game: &Game| actions::remove_shortcuts(std::slice::from_ref(game), settings.restart_idle_steam, &shared);
            let remove_vibepollo = |game: &Game| {
                let steam = backend.steam.locate()?;
                let grid = steam_grid(&steam)?;
                let mut api = backend.vibepollo.connect()?;
                vibepollo::change(api.as_mut(), std::slice::from_ref(game), false, vibepollo::Library { root: &root, steam: &steam, catalog: &backend.catalog(), state: &shared }, &grid).map(|_| ())
            };
            let forget = |game: &Game| forget_game(game, dir.as_deref());
            let deck = |_: &Game| deck_now(&backend, &others, &root, dir.as_deref());
            let actions = uninstall::Actions {
                processes: &system::WindowsProcesses,
                trash: &uninstall::SystemTrash,
                remove_steam: &remove_steam,
                remove_vibepollo: &remove_vibepollo,
                forget: &forget,
                deck: &deck,
            };
            uninstall::execute(&game, &plan, &context, &actions, &uninstall::Choice { leftovers: leftovers.clone(), permanent: settings.uninstall_permanent }, &mut tracker)
        })();
        let run = tracker.finish(&result);
        let lines: Vec<String> = run.steps.iter().filter(|step| step.status == steps::Status::Done).map(|step| format!("{}: {}", step.title, step.summary)).collect();
        match &result {
            Ok(freed) => event(&shared, "uninstalled", Some(&game), format!("Uninstalled · {} freed", steps::bytes(*freed)), lines.join("\n")),
            Err(error) if error == steps::CANCELLED => event(&shared, "warning", Some(&game), "Uninstall cancelled", format!("Finished steps stay done.\n{}", lines.join("\n"))),
            Err(error) => {
                let problem = steps::friendly(error);
                event(&shared, "error", Some(&game), format!("Uninstall stopped: {}", problem.title), format!("{}\n{}\nDetails: {}", problem.hint, lines.join("\n"), problem.raw));
            }
        }
        set_progress(&shared, "Refreshing library", None, 1, 1);
        if let Err(error) = run_job(&backend, root.clone(), "scan", settings.restart_idle_steam, None, history_path, &shared) {
            event(&shared, "error", None, "Scan stopped", error);
        }
        if let Ok(mut running) = shared.lock() {
            running.view.outcome = Some(i32::from(result.is_err()));
        }
    });
    Ok(())
}

/// This area's commands, routed here by their name prefix (see `commands::handler`).
pub(crate) fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![uninstall_preview, uninstall_game]
}
