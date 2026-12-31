use crate::*;
use serde::Serialize;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    thread,
};
use tauri::{Manager, State};

pub(crate) fn deck_config() -> deck::Config {
    let settings = settings::current();
    deck::Config {
        moonlight_host: settings.deck_moonlight_host,
        stream: deck::Stream { resolution: settings.deck_resolution, fps: settings.deck_fps, bitrate: settings.deck_bitrate },
        steam_collection: settings.deck_steam_collection,
        local_collection: settings.deck_local_collection,
        kind_collections: settings.deck_kind_collections,
        extra: Vec::new(),
        removed: Vec::new(),
        local: std::collections::BTreeMap::new(),
    }
}

pub(crate) fn deck_key(key: &str) -> String {
    if key.starts_with('/') { key.to_owned() } else { key.replace('/', "\\").to_lowercase() }
}

pub(crate) fn on_deck(keys: &std::collections::BTreeSet<String>, key: &str) -> bool {
    let wanted = deck_key(key);
    keys.iter().any(|item| deck_key(item) == wanted)
}

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Exclusion {
    title: String,
    reason: String,
    key: Option<String>,
}

#[tauri::command]
pub(crate) async fn deck_exclusions(state: State<'_, Shared>) -> Result<Vec<Exclusion>> {
    let shared = state.inner().clone();
    blocking(move || {
        let (games, root, dir) = {
            let running = shared.lock().text()?;
            (running.view.games.clone(), running.root.clone().unwrap_or_else(|| PathBuf::from(settings::current().games_folder)), running.data_dir.clone())
        };
        let settings = settings::current();
        let meta: collections::MetaCache = dir.map_or_default(|dir| collections::load(&dir.join("meta.json")));
        let apps = vibepollo::current_apps().unwrap_or_default();
        let mut list: Vec<Exclusion> = apps["apps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|app| {
                let title = app["name"].as_str()?.to_owned();
                let game = vibepollo::matching_game(app, &games, &root);
                let kind = app_store_id(game, app, &meta).and_then(|id| meta.apps.get(&id)).map(collections::kind_of);
                collections::excluded(&title, kind.as_deref(), game.map(Game::key).as_deref(), &settings).map(|reason| Exclusion { title, reason: reason.into(), key: game.map(Game::key) })
            })
            .collect();
        for title in &settings.deck_excluded {
            if !list.iter().any(|item| item.title.eq_ignore_ascii_case(title)) {
                list.push(Exclusion { title: title.clone(), reason: "Excluded app".into(), key: None });
            }
        }
        Ok(list)
    })
    .await
}

#[tauri::command]
pub(crate) fn deck_exclude(title: Option<String>, key: Option<String>, exclude: bool, state: State<'_, Shared>) -> Result<settings::Settings> {
    let dir = state.lock().text()?.data_dir.clone().ok_or("The app data folder is not ready.")?;
    let mut next = settings::current();
    if let Some(key) = key {
        next.deck_excluded_games.retain(|item| item != &key);
        if exclude {
            next.deck_excluded_games.push(key);
        }
    }
    if let Some(title) = title {
        next.deck_excluded.retain(|item| !item.eq_ignore_ascii_case(&title));
        next.deck_included.retain(|item| !item.eq_ignore_ascii_case(&title));
        if exclude {
            next.deck_excluded.push(title);
        } else {
            next.deck_included.push(title);
        }
    }
    settings::save(&dir, next)
}

/// The window's channel for Deck and uninstall step events, registered once at startup by
/// `deck_watch_runs`. Runs started without a caller (automatic Deck syncs) still reach it.
static RUN_WATCHER: Mutex<Option<tauri::ipc::Channel<steps::Event>>> = Mutex::new(None);

#[tauri::command]
pub(crate) fn deck_watch_runs(runs: tauri::ipc::Channel<steps::Event>) {
    if let Ok(mut watcher) = RUN_WATCHER.lock() {
        *watcher = Some(runs);
    }
}

pub(crate) struct TauriSink {
    app: tauri::AppHandle,
    run: Mutex<Option<steps::Run>>,
    channel: &'static str,
}

impl TauriSink {
    fn new(app: tauri::AppHandle) -> Self {
        Self::on(app, "deck-run")
    }

    pub(crate) fn on(app: tauri::AppHandle, channel: &'static str) -> Self {
        Self { app, run: Mutex::new(None), channel }
    }
}

impl steps::Sink for TauriSink {
    fn emit(&self, event: &steps::Event) {
        if let Ok(mut current) = self.run.lock() {
            match event {
                steps::Event::Start { run } | steps::Event::Finish { run } => *current = Some(run.clone()),
                steps::Event::Step { step, .. } => {
                    if let Some(run) = current.as_mut()
                        && let Some(slot) = run.steps.iter_mut().find(|slot| slot.id == step.id)
                    {
                        *slot = step.clone();
                    }
                }
            }
            if let Some(run) = current.as_ref().filter(|_| self.channel == "deck-run") {
                steps::remember(run);
            }
        }
        let _ = &self.app;
        let watcher = RUN_WATCHER.lock().ok().and_then(|watcher| watcher.clone());
        if let Some(watcher) = watcher
            && let Err(error) = watcher.send(event.clone())
        {
            tracing::warn!(channel = self.channel, %error, "Could not send a step event to the window");
        }
    }
}

pub(crate) fn deck_target_label() -> String {
    let settings = settings::current();
    format!("{}@{}", settings.deck_user, settings.deck_host)
}

pub(crate) fn plain_error(error: &str) -> String {
    let problem = steps::friendly(error);
    format!("{}. {}", problem.title, problem.hint)
}

#[tauri::command]
pub(crate) async fn deck_test(app: tauri::AppHandle) -> Result<String> {
    let dir = app.path().app_local_data_dir().ok();
    blocking(move || {
        let _active = steps::Active::claim()?;
        let backend = Backend::real()?;
        let settings = settings::current();
        let sink = TauriSink::new(app);
        let mut tracker = steps::Tracker::new("test", &deck_target_label(), &steps::StepId::TEST, &sink, Some(steps::cancel_flag()));
        let result = deck::connect(&mut tracker, backend.deck.as_ref(), &settings.deck_user, &settings.deck_host).and_then(|files| deck::test_connection(files.as_ref(), &deck_config(), &mut tracker));
        let run = tracker.finish(&result);
        if let Some(dir) = &dir {
            steps::save_last(dir, &run);
        }
        result.map_err(|error| plain_error(&error).into())
    })
    .await
}

#[tauri::command]
pub(crate) fn deck_cancel() -> bool {
    steps::request_cancel()
}

#[tauri::command]
pub(crate) fn deck_last_run(app: tauri::AppHandle) -> Option<steps::Run> {
    steps::last(app.path().app_local_data_dir().ok().as_deref())
}

pub fn deck_apply(files: &dyn deck::Files, plan: &DeckPlan, now: u64, dry_run: bool, tracker: &mut steps::Tracker) -> Result<deck::Report> {
    if !dry_run {
        let report = deck::sync_tracked(files, &plan.wanted, &plan.config, now, tracker)?;
        deck::verify(files, &plan.wanted, &report, tracker)?;
        return Ok(report);
    }
    let report = deck::preview_tracked(files, &plan.wanted, &plan.config, tracker)?;
    let size: u64 = plan.wanted.iter().flat_map(|item| item.art.iter()).map(|(_, bytes)| bytes.len() as u64).sum();
    use steps::StepId;
    tracker.skip(StepId::Artwork, format!("Dry run: would upload {} file(s), {}", report.artwork, steps::bytes(size)));
    tracker.skip(StepId::Shortcuts, "Dry run: not written");
    tracker.skip(StepId::Collections, "Dry run: not written");
    tracker.skip(StepId::Restart, "Dry run: Steam left running");
    tracker.skip(StepId::Verify, "Dry run: nothing to verify");
    Ok(report)
}

pub(crate) fn deck_art(game: Option<&Game>, app: &serde_json::Value, grid: Option<&Path>, catalog: &catalog::Catalog) -> Vec<(artwork::Kind, Vec<u8>)> {
    use artwork::Kind;
    let name = app["name"].as_str().unwrap_or_default();
    let store = game
        .and_then(artwork::store_id)
        .or_else(|| app["steam-id"].as_str().and_then(|id| id.parse().ok()))
        .or_else(|| app["cmd"].as_str().and_then(|cmd| cmd.split("rungameid/").nth(1)).and_then(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>().parse().ok()));
    let mut store_art: Option<Vec<catalog::Art>> = None;
    let mut found = Vec::new();
    for kind in [Kind::Capsule, Kind::Wide, Kind::Hero, Kind::Logo, Kind::Icon] {
        let custom = game.and_then(artwork::grid_id).zip(grid).and_then(|(id, grid)| artwork::current(grid, id, kind)).and_then(|file| fs::read(file).ok());
        let mut bytes = custom;
        if bytes.is_none()
            && kind != Kind::Icon
            && let Some(id) = store
        {
            let list = store_art.get_or_insert_with(|| catalog.artwork(id, name).unwrap_or_default());
            bytes = list.iter().find(|image| image.suffix.split_once('.').is_some_and(|(suffix, _)| suffix == kind.suffix())).map(|image| image.bytes.clone());
        }
        if bytes.is_none() && kind == Kind::Capsule {
            bytes = app["image-path"].as_str().and_then(|path| fs::read(path).ok());
        }
        if let Some(bytes) = bytes.filter(|bytes| artwork::extension(bytes).is_ok()) {
            found.push((kind, bytes));
        }
    }
    found
}

pub struct DeckPlan {
    pub wanted: Vec<deck::Wanted>,
    pub keys: std::collections::BTreeSet<String>,
    /// Games streamed through Vibepollo that the skip rules keep off the Deck.
    pub skipped: std::collections::BTreeSet<String>,
    pub config: deck::Config,
}

pub fn deck_plan(backend: &Backend, games: &[Game], root: &Path, dir: Option<&Path>, remove: bool, progress: impl Fn(Option<&Game>, usize, usize)) -> Result<DeckPlan> {
    let mut wanted = Vec::new();
    let mut keys = std::collections::BTreeSet::new();
    let mut titles: std::collections::BTreeMap<String, Vec<String>> = std::collections::BTreeMap::new();
    let settings = settings::current();
    let mut config = deck_config();
    if remove {
        if let Some(dir) = dir {
            config.removed = collections::load::<collections::Store>(&dir.join("collections.json")).synced_deck;
            config.kind_collections = false;
        }
        return Ok(DeckPlan { wanted, keys, skipped: std::collections::BTreeSet::default(), config });
    }
    if settings.deck_copy_tile == settings::DeckCopyTile::Shared
        && let Some(dir) = dir
    {
        config.local = copies::local_tiles(dir);
    }
    let apps = backend.apps()?;
    let catalog = backend.catalog();
    let grid = backend.steam.locate().ok().and_then(|steam| steam_grid(&steam).ok());
    let meta = match dir {
        Some(dir) if !backend.read_only => fill_meta(dir, games, &catalog),
        Some(dir) => collections::load(&dir.join("meta.json")),
        None => collections::MetaCache::default(),
    };
    let skipped = std::cell::RefCell::new(std::collections::BTreeSet::new());
    let list: Vec<&serde_json::Value> = apps["apps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|app| app["name"].as_str().is_some_and(|name| !name.trim().is_empty()))
        .filter(|app| {
            let game = vibepollo::matching_game(app, games, root);
            let kind = app_store_id(game, app, &meta).and_then(|id| meta.apps.get(&id)).map(collections::kind_of);
            let keep = collections::excluded(app["name"].as_str().unwrap_or_default(), kind.as_deref(), game.map(Game::key).as_deref(), &settings).is_none();
            if !keep && let Some(game) = game {
                skipped.borrow_mut().insert(game.key());
            }
            keep
        })
        .collect();
    let skipped = skipped.into_inner();
    for (index, app) in list.iter().enumerate() {
        let game = vibepollo::matching_game(app, games, root);
        progress(game, index, list.len());
        let title = app["name"].as_str().unwrap_or_default().to_owned();
        if let Some(game) = game {
            keys.insert(game.key());
            titles.entry(game.key()).or_default().push(title.clone());
        }
        wanted.push(deck::Wanted { title, steam: vibepollo::launches_steam(app), art: deck_art(game, app, grid.as_deref(), &catalog) });
    }
    if let Some(dir) = dir {
        let facts = build_facts(games, &keys, &meta);
        let store = load_store(dir, &facts)?;
        for collection in store.collections.iter().filter(|collection| collection.sync_deck) {
            let names = collections::members(collection, &facts).iter().flat_map(|key| titles.get(key).cloned().unwrap_or_default()).collect();
            config.extra.push((collection.id.clone(), collection.name.clone(), names));
        }
        config.removed = store.synced_deck.iter().filter(|id| !config.extra.iter().any(|(extra, _, _)| extra == *id)).cloned().collect();
    }
    Ok(DeckPlan { wanted, keys, skipped, config })
}

pub fn deck_files(backend: &Backend) -> Result<Box<dyn deck::Files + Send>> {
    let settings = settings::current();
    backend.deck.connect(&settings.deck_user, &settings.deck_host)
}

#[tauri::command]
pub(crate) fn deck_sync(remove: bool, state: State<'_, Shared>, app: tauri::AppHandle) -> Result<()> {
    start_deck_sync(state.inner().clone(), app, remove, false)
}

pub(crate) fn start_deck_sync(shared: Shared, app: tauri::AppHandle, remove: bool, auto: bool) -> Result<()> {
    let backend = Backend::real()?;
    let active = steps::Active::claim()?;
    let (games, root, dir) = {
        let mut running = shared.lock().text()?;
        if running.view.busy {
            return Err(crate::AppError::busy());
        }
        running.view.busy = true;
        running.view.outcome = None;
        (running.view.games.clone(), running.root.clone().unwrap_or_else(|| PathBuf::from(settings::current().games_folder)), running.data_dir.clone())
    };
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        let _active = active;
        let sink = TauriSink::new(app);
        let mut tracker = steps::Tracker::new(if remove { "remove" } else { "sync" }, &deck_target_label(), &steps::StepId::SYNC, &sink, Some(steps::cancel_flag()));
        let result = (|| -> Result<(deck::Report, std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)> {
            set_progress(&shared, "Connecting to the Steam Deck", None, 0, 1);
            let settings = settings::current();
            let files = deck::connect(&mut tracker, backend.deck.as_ref(), &settings.deck_user, &settings.deck_host)?;
            set_progress(&shared, if remove { "Removing from Steam Deck" } else { "Preparing Steam Deck sync" }, None, 0, 1);
            let plan = deck_plan(&backend, &games, &root, dir.as_deref(), remove, |game, index, total| set_progress(&shared, "Collecting artwork for the Deck", game, index, total))?;
            set_progress(&shared, "Writing to the Steam Deck", None, 0, 1);
            let now = crate::now();
            let report = deck_apply(files.as_ref(), &plan, now, false, &mut tracker)?;
            if let Some(dir) = dir.as_deref() {
                let file = dir.join("collections.json");
                let mut store: collections::Store = collections::load(&file);
                store.synced_deck = plan.config.extra.iter().map(|(id, _, _)| id.clone()).collect();
                collections::save(&file, &store)?;
            }
            Ok((report, plan.keys, plan.skipped))
        })();
        let run = tracker.finish(&result);
        if let Some(dir) = &dir {
            steps::save_last(dir, &run);
        }
        let failed = result.is_err();
        report_sync(&shared, &run, result, remove, auto, dir.as_deref());
        if let Ok(mut running) = shared.lock() {
            running.view.busy = false;
            running.view.progress = None;
            running.view.outcome = Some(i32::from(failed));
        }
    });
    Ok(())
}

fn report_sync(
    shared: &Shared,
    run: &steps::Run,
    result: Result<(deck::Report, std::collections::BTreeSet<String>, std::collections::BTreeSet<String>)>,
    remove: bool,
    auto: bool,
    dir: Option<&Path>,
) {
    match result {
        Ok((report, keys, skipped)) => {
            if let Some(dir) = &dir {
                let _ = system::write_atomic(&dir.join("deck.json"), &serde_json::to_vec(&keys).unwrap_or_default());
                let _ = system::write_atomic(&dir.join("deck-skipped.json"), &serde_json::to_vec(&skipped).unwrap_or_default());
            }
            if let Ok(mut running) = shared.lock() {
                running.deck = keys;
                running.deck_skipped = skipped;
            }
            if auto && report.added + report.updated + report.removed == 0 {
                log(shared, "Deck updated automatically · nothing changed");
                return;
            }
            let title = if remove {
                "Removed from Steam Deck"
            } else if auto {
                "Deck updated automatically"
            } else {
                "Synced to Steam Deck"
            };
            event(
                shared,
                "deck",
                None,
                title,
                format!(
                    "{} added, {} updated, {} removed, {} artwork files. Steam account {} on {}.{} Steam on the Deck was closed so it reloads the library.",
                    report.added,
                    report.updated,
                    report.removed,
                    report.artwork,
                    report.user,
                    settings::current().deck_host,
                    if report.host.is_empty() { String::new() } else { format!(" Moonlight streams from {}.", report.host) }
                ),
            );
        }
        Err(error) if error == steps::CANCELLED => {
            let stopped = run.steps.iter().find(|step| step.status == steps::Status::Cancelled).map_or("the next step", |step| step.title.as_str());
            event(shared, "warning", None, "Steam Deck sync cancelled", format!("Stopped before {stopped}. Steps that finished stay applied; nothing else was written."));
        }
        Err(error) => {
            let problem = steps::friendly(&error);
            let wrote = run.steps.iter().any(|step| matches!(step.id, steps::StepId::Artwork | steps::StepId::Shortcuts | steps::StepId::Collections) && step.status == steps::Status::Done);
            event(
                shared,
                "error",
                None,
                if wrote { "Steam Deck sync stopped part way" } else { "Steam Deck was not changed" },
                format!("{}. {} Details: {}", problem.title, problem.hint, problem.raw),
            );
        }
    }
}

fn data_dir(state: &Shared) -> Result<PathBuf> {
    state.lock().text()?.data_dir.clone().ok_or_else(|| "The app data folder is not ready.".into())
}

/// Send to Deck: copies a game to the Deck in the background and keeps the copy in step.
#[tauri::command]
pub(crate) fn deck_copy_send(key: String, state: State<'_, Shared>) -> Result<()> {
    let shared = state.inner().clone();
    copies::start_send(shared.clone(), data_dir(&shared)?, vec![key])
}

/// Deletes a game's copy from the Deck.
#[tauri::command]
pub(crate) async fn deck_copy_remove(key: String, state: State<'_, Shared>) -> Result<()> {
    let shared = state.inner().clone();
    blocking(move || copies::remove(&shared, &data_dir(&shared)?, &key)).await
}

/// Compares every file of a copy with the PC by checksum and repairs what differs. Returns how many were damaged.
#[tauri::command]
pub(crate) async fn deck_copy_verify(key: String, state: State<'_, Shared>) -> Result<usize> {
    let shared = state.inner().clone();
    blocking(move || copies::verify_all(&shared, &data_dir(&shared)?, &key)).await
}

/// Checks every copy against the Deck now.
#[tauri::command]
pub(crate) async fn deck_copy_check(state: State<'_, Shared>) -> Result<()> {
    let shared = state.inner().clone();
    blocking(move || {
        copies::check(&shared, &data_dir(&shared)?, false);
        Ok(())
    })
    .await
}

/// This area's commands, routed here by their name prefix (see `commands::handler`).
pub(crate) fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![
        deck_exclusions,
        deck_exclude,
        deck_test,
        deck_cancel,
        deck_last_run,
        deck_sync,
        deck_watch_runs,
        deck_copy_send,
        deck_copy_remove,
        deck_copy_check,
        deck_copy_verify,
        super::deck_setup::deck_sign_in,
        super::deck_setup::deck_save_password,
        super::deck_setup::deck_forget_password,
        super::deck_setup::deck_use_agent,
        super::deck_setup::deck_find,
        super::deck_setup::deck_use_key,
        super::deck_setup::deck_trust_host,
        super::deck_setup::deck_check
    ]
}
