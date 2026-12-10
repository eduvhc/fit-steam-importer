use crate::*;
use serde::Serialize;
use serde_json::Value;
use std::{
    collections::{HashMap, hash_map::DefaultHasher},
    hash::{Hash, Hasher},
    net::{TcpStream, ToSocketAddrs},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tauri::{Emitter, Manager};

pub const CHANNEL: &str = "fit://delta";
pub const PRESENCE: &str = "fit://presence";
pub const DECK: &str = "fit://deck";

/// `fit://presence`: Steam (0), Vibepollo (1) or the network (2) came or went.
#[derive(Clone, Serialize, specta::Type)]
pub struct PresenceChange {
    pub field: u8,
    pub value: bool,
}

/// `fit://deck`: the Deck answered or stopped answering.
#[derive(Clone, Serialize, specta::Type)]
pub struct DeckReachable {
    pub online: bool,
}
pub const DECK_EVERY: Duration = Duration::from_secs(10);
/// While the window is hidden or minimised, presence is checked this often instead.
pub const HIDDEN_EVERY: Duration = Duration::from_secs(30);
/// A change is only believed after a second probe this much later, so a flapping link does not flicker.
pub const CONFIRM: Duration = Duration::from_secs(2);
pub const DECK_LONGEST: Duration = Duration::from_secs(120);

#[derive(Serialize, Default, Clone, specta::Type)]
pub struct Delta {
    pub seq: u64,
    pub upsert: Vec<Game>,
    pub remove: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub status: Option<Status>,
    pub append: Vec<activity::Activity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reset: Option<Vec<activity::Activity>>,
}

impl Delta {
    pub fn is_empty(&self) -> bool {
        self.upsert.is_empty() && self.remove.is_empty() && self.order.is_none() && self.status.is_none() && self.append.is_empty() && self.reset.is_none()
    }
}

#[derive(Default)]
pub struct Differ {
    seq: u64,
    games: HashMap<String, String>,
    order: Vec<String>,
    status: Option<Status>,
    log: Vec<String>,
}

pub type Live = Arc<Mutex<Differ>>;

/// The status part of the view, as sent in a delta (camelCase like the snapshot).
#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename = "LiveStatus", rename_all = "camelCase")]
pub struct Status {
    pub busy: bool,
    pub waiting: bool,
    pub outcome: Option<i32>,
    pub progress: Option<crate::Progress>,
    pub prompt: Option<crate::Prompt>,
    pub deck_online: Option<bool>,
    pub steam_running: Option<bool>,
    pub vibepollo_up: Option<bool>,
    pub network_online: Option<bool>,
    pub vibepollo_apps: Option<usize>,
    pub undo: Option<u64>,
    pub deck_note: Option<String>,
}

fn status_of(view: &Snapshot) -> Status {
    Status {
        busy: view.busy,
        waiting: view.waiting,
        outcome: view.outcome,
        progress: view.progress.clone(),
        prompt: view.prompt.clone(),
        deck_online: view.deck_online,
        steam_running: view.steam_running,
        vibepollo_up: view.vibepollo_up,
        network_online: view.network_online,
        vibepollo_apps: view.vibepollo_apps,
        undo: view.undo,
        deck_note: view.deck_note.clone(),
    }
}

fn entry_id(entry: &activity::Activity) -> String {
    serde_json::to_string(entry).unwrap_or_default()
}

impl Differ {
    pub fn prime(&mut self, view: &mut Snapshot) {
        self.seq += 1;
        view.seq = self.seq;
        self.games = view.games.iter().map(|game| (game.key(), serde_json::to_string(game).unwrap_or_default())).collect();
        self.order = view.games.iter().map(Game::key).collect();
        self.status = Some(status_of(view));
        self.log = view.log.iter().map(entry_id).collect();
    }

    pub fn diff(&mut self, view: &Snapshot) -> Delta {
        let mut delta = Delta::default();
        let mut seen = HashMap::with_capacity(view.games.len());
        for game in &view.games {
            let key = game.key();
            let body = serde_json::to_string(game).unwrap_or_default();
            if self.games.get(&key) != Some(&body) {
                delta.upsert.push(game.clone());
            }
            seen.insert(key, body);
        }
        delta.remove = self.order.iter().filter(|key| !seen.contains_key(*key)).cloned().collect();
        let order: Vec<String> = view.games.iter().map(Game::key).collect();
        if order != self.order {
            delta.order = Some(order.clone());
        }
        let status = status_of(view);
        if self.status.as_ref() != Some(&status) {
            delta.status = Some(status.clone());
        }
        let log: Vec<String> = view.log.iter().map(entry_id).collect();
        if log != self.log {
            let kept = self.log.last().and_then(|last| log.iter().rposition(|entry| entry == last));
            match kept {
                Some(index) if log[..=index].ends_with(&self.log[self.log.len() - (index + 1).min(self.log.len())..]) => delta.append = view.log[index + 1..].to_vec(),
                None if self.log.is_empty() => delta.append = view.log.clone(),
                _ => delta.reset = Some(view.log.clone()),
            }
        }
        if !delta.is_empty() {
            self.seq += 1;
            delta.seq = self.seq;
            self.games = seen;
            self.order = order;
            self.status = Some(status);
            self.log = log;
        }
        delta
    }
}

pub fn view(running: &Running) -> Snapshot {
    let mut view = running.view.clone();
    if let Some(held) = &running.held {
        view.games = held.clone();
    }
    let excluded = settings::current().deck_excluded_games;
    for game in &mut view.games {
        game.deck = on_deck(&running.deck, &game.key());
        game.deck_excluded = excluded.contains(&game.key()) || running.deck_skipped.contains(&game.key());
        game.deck_copy = running.copies.get(&game.key()).cloned();
    }
    view
}

pub struct Watch {
    last: Option<u64>,
    pending: Option<(u64, Instant)>,
    quiet: Duration,
}

impl Watch {
    pub fn new(quiet: Duration) -> Self {
        Self { last: None, pending: None, quiet }
    }

    pub fn observe(&mut self, print: u64, now: Instant) -> bool {
        let Some(last) = self.last else {
            self.last = Some(print);
            return false;
        };
        if print == last {
            self.pending = None;
            return false;
        }
        match self.pending {
            Some((seen, since)) if seen == print => {
                if now.duration_since(since) < self.quiet {
                    return false;
                }
                self.last = Some(print);
                self.pending = None;
                true
            }
            _ => {
                self.pending = Some((print, now));
                if self.quiet.is_zero() {
                    self.last = Some(print);
                    self.pending = None;
                    return true;
                }
                false
            }
        }
    }
}

pub fn folder_print(root: &Path, files: &[PathBuf]) -> u64 {
    let mut hasher = DefaultHasher::new();
    if root.is_dir() {
        for folder in catalog::game_folders(root) {
            folder.hash(&mut hasher);
            stamp(&folder).hash(&mut hasher);
        }
    }
    for file in files {
        stamp(file).hash(&mut hasher);
    }
    hasher.finish()
}

pub fn apps_print(apps: &Value) -> u64 {
    let mut hasher = DefaultHasher::new();
    for app in apps["apps"].as_array().into_iter().flatten() {
        app["name"].as_str().hash(&mut hasher);
        app["uuid"].as_str().hash(&mut hasher);
        app["image-path"].as_str().hash(&mut hasher);
        app["cmd"].as_str().hash(&mut hasher);
    }
    hasher.finish()
}

pub fn reachable(host: &str, port: u16, timeout: Duration) -> bool {
    let host = host.trim();
    if host.is_empty() {
        return false;
    }
    let target = if host.contains(':') && !host.starts_with('[') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
    let Ok(addresses) = target.to_socket_addrs() else { return false };
    addresses.into_iter().any(|address| TcpStream::connect_timeout(&address, timeout).is_ok())
}

pub struct Probe {
    pub online: Option<bool>,
    candidate: Option<bool>,
    next: Option<Instant>,
    delay: Duration,
    /// The normal interval: shorter while the window is visible.
    pub every: Duration,
}

impl Default for Probe {
    fn default() -> Self {
        Self { online: None, candidate: None, next: None, delay: DECK_EVERY, every: DECK_EVERY }
    }
}

impl Probe {
    pub fn due(&self, now: Instant) -> bool {
        self.next.is_none_or(|next| now >= next)
    }

    pub fn delay(&self) -> Duration {
        self.delay
    }

    /// True only when the state really changed: the first answer, or the same new answer twice in a row.
    pub fn record(&mut self, online: bool, now: Instant) -> bool {
        let changed = match self.online {
            None => true,
            Some(current) if current == online => false,
            Some(_) if self.candidate == Some(online) => true,
            Some(_) => {
                self.candidate = Some(online);
                self.next = Some(now + CONFIRM);
                return false;
            }
        };
        self.candidate = None;
        self.delay = if online || changed { self.every } else { (self.delay * 2).clamp(self.every, DECK_LONGEST) };
        self.next = Some(now + self.delay);
        self.online = Some(online);
        changed
    }
}

/// Steam, Vibepollo and the internet: cheap local checks, published only when they change.
#[derive(Default)]
pub struct Presence {
    pub steam: Probe,
    pub vibepollo: Probe,
    pub network: Probe,
}

fn sense(app: &tauri::AppHandle, shared: &Shared, presence: &mut Presence, every: Duration) {
    use crate::system::Processes;
    let now = Instant::now();
    for (probe, field) in [(&mut presence.steam, 0), (&mut presence.vibepollo, 1), (&mut presence.network, 2)] {
        probe.every = every;
        if !probe.due(now) {
            continue;
        }
        let value = match field {
            0 => crate::system::WindowsProcesses.is_running("steam.exe").unwrap_or(false),
            1 => reachable("127.0.0.1", 47990, Duration::from_millis(400)),
            _ => reachable("store.steampowered.com", 443, Duration::from_millis(1500)),
        };
        if probe.record(value, Instant::now()) {
            if let Ok(mut running) = shared.lock() {
                match field {
                    0 => running.view.steam_running = Some(value),
                    1 => running.view.vibepollo_up = Some(value),
                    _ => running.view.network_online = Some(value),
                }
            }
            if let Err(error) = app.emit(PRESENCE, PresenceChange { field, value }) {
                tracing::warn!(%error, "Could not send a presence change to the window");
            }
        }
    }
}

fn window_visible(app: &tauri::AppHandle) -> bool {
    app.webview_windows().values().next().is_none_or(|window| window.is_visible().unwrap_or(true) && !window.is_minimized().unwrap_or(false))
}
fn watched_files(running: &Running) -> Vec<PathBuf> {
    let mut files = vec![PathBuf::from(vibepollo::APPS)];
    if let Some(vdf) = &running.steam_vdf {
        files.push(vdf.clone());
    }
    if let Some(grid) = &running.grid {
        files.push(grid.clone());
    }
    files
}

fn pump(app: &tauri::AppHandle, shared: &Shared, live: &Live) {
    let Ok(mut differ) = live.lock() else { return };
    let delta = {
        let Ok(running) = shared.lock() else { return };
        differ.diff(&view(&running))
    };
    if !delta.is_empty()
        && let Err(error) = app.emit(CHANNEL, &delta)
    {
        tracing::warn!(%error, "Could not send a view update to the window");
    }
}

fn rescan(app: &tauri::AppHandle, shared: &Shared, reason: &str) {
    let settings = settings::current();
    if !settings.rescan_on_change {
        return;
    }
    let Some(root) = shared.lock().ok().and_then(|running| running.root.clone()) else { return };
    let Ok(dir) = app.path().app_local_data_dir() else { return };
    log(shared, format!("Change noticed ({reason}), refreshing the library"));
    let _ = start_job(shared.clone(), root, "scan".into(), false, dir.join("launch-tests.json"));
}

pub fn start(app: tauri::AppHandle) {
    let shared = app.state::<Shared>().inner().clone();
    let live = app.state::<Live>().inner().clone();
    {
        let (app, shared) = (app.clone(), shared.clone());
        thread::spawn(move || {
            let mut folders = Watch::new(Duration::from_millis(1500));
            let mut apps = Watch::new(Duration::ZERO);
            let mut last_folders = Instant::now().checked_sub(Duration::from_secs(5)).unwrap();
            let mut last_apps = Instant::now().checked_sub(Duration::from_secs(60)).unwrap();
            loop {
                pump(&app, &shared, &live);
                let now = Instant::now();
                let (busy, root, files) = match shared.lock() {
                    Ok(running) => (running.view.busy, running.root.clone(), watched_files(&running)),
                    Err(_) => return,
                };
                if now.duration_since(last_folders) >= Duration::from_secs(1) {
                    last_folders = now;
                    if let Some(root) = root.filter(|_| !busy)
                        && folders.observe(folder_print(&root, &files), now)
                    {
                        rescan(&app, &shared, "games folder or Steam files");
                    }
                }
                if now.duration_since(last_apps) >= Duration::from_secs(30) && !busy {
                    last_apps = now;
                    if let Ok(list) = vibepollo::current_apps() {
                        let count = list["apps"].as_array().map_or(0, Vec::len);
                        if let Ok(mut running) = shared.lock() {
                            running.view.vibepollo_apps = Some(count);
                        }
                        if apps.observe(apps_print(&list), now) {
                            rescan(&app, &shared, "Vibepollo apps");
                        }
                    }
                }
                thread::sleep(Duration::from_millis(120));
            }
        });
    }
    thread::spawn(move || {
        let mut probe = Probe::default();
        let mut presence = Presence::default();
        let mut auto = AutoSync::default();
        let mut copies_checked: Option<Instant> = None;
        loop {
            let settings = settings::current();
            let every = if window_visible(&app) { DECK_EVERY } else { HIDDEN_EVERY };
            probe.every = every;
            sense(&app, &shared, &mut presence, every);
            let now = Instant::now();
            if !settings.deck_enabled || settings.deck_host.trim().is_empty() {
                if probe.online.is_some() {
                    probe = Probe::default();
                    if let Ok(mut running) = shared.lock() {
                        running.view.deck_online = None;
                    }
                }
            } else if probe.due(now) {
                let online = reachable(&settings.deck_host, 22, Duration::from_millis(1500));
                let changed = probe.record(online, Instant::now());
                if changed {
                    if let Ok(mut running) = shared.lock() {
                        running.view.deck_online = Some(online);
                    }
                    if let Err(error) = app.emit(DECK, DeckReachable { online }) {
                        tracing::warn!(%error, "Could not send the Deck state to the window");
                    }
                }
                if !online {
                    note(&shared, None);
                }
                if auto.observe(online, changed) {
                    auto.deferred = try_auto_sync(&app, &shared);
                }
                watch_copies(&app, &shared, online, changed, &mut copies_checked, every);
            }
            thread::sleep(Duration::from_millis(500));
        }
    });
}

/// Copies on the Deck (Send to Deck) are checked when the Deck comes online and then every
/// [`COPIES_EVERY`] (three times as long while the window is hidden), so the window always shows
/// whether each copy is in step. Copies that are behind are sent when automatic Deck updates are on,
/// which also resumes a copy cut short by a dropped link or by Fit closing.
pub const COPIES_EVERY: Duration = Duration::from_secs(30);

fn watch_copies(app: &tauri::AppHandle, shared: &Shared, online: bool, changed: bool, last: &mut Option<Instant>, every: Duration) {
    if !online {
        if changed {
            copies::offline(shared, "The Deck is offline. The copy is checked again when it is back.");
        }
        *last = None;
        return;
    }
    let period = if every == DECK_EVERY { COPIES_EVERY } else { COPIES_EVERY * 3 };
    if last.is_some_and(|at| at.elapsed() < period) || copies::sending() {
        return;
    }
    *last = Some(Instant::now());
    let Ok(dir) = app.path().app_local_data_dir() else { return };
    let resume = auto_sync_allowed(&settings::current());
    let shared = shared.clone();
    thread::spawn(move || copies::check(&shared, &dir, resume));
}

#[derive(Default)]
pub struct AutoSync {
    pub seen: bool,
    pub deferred: bool,
}

impl AutoSync {
    pub fn observe(&mut self, online: bool, changed: bool) -> bool {
        let first = !self.seen;
        self.seen = true;
        if !online {
            self.deferred = false;
            return false;
        }
        (changed && !first) || self.deferred
    }
}

pub fn pending_deck_changes(games: &[Game]) -> usize {
    games.iter().filter(|game| (game.vibepollo.is_some() && !game.deck_excluded) != game.deck).count()
}

pub fn auto_sync_allowed(settings: &settings::Settings) -> bool {
    settings.deck_enabled && settings.deck_auto_sync && std::env::var_os("FIT_NO_AUTO_SYNC").is_none()
}

fn note(shared: &Shared, text: Option<&str>) {
    if let Ok(mut running) = shared.lock() {
        running.view.deck_note = text.map(str::to_owned);
    }
}

fn try_auto_sync(app: &tauri::AppHandle, shared: &Shared) -> bool {
    if !auto_sync_allowed(&settings::current()) {
        return false;
    }
    let (busy, pending) = match shared.lock() {
        Ok(running) => (running.view.busy, pending_deck_changes(&view(&running).games)),
        Err(_) => return false,
    };
    if busy {
        return true;
    }
    if pending == 0 {
        note(shared, None);
        return false;
    }
    let running = Backend::real().and_then(|backend| deck_files(&backend)).and_then(|files| deck::game_running(files.as_ref()));
    match running {
        Ok(true) => {
            note(shared, Some("A game is running on the Deck · the update waits"));
            log(shared, "Deck online with changes waiting, but a game is running there; the automatic update waits");
            true
        }
        Ok(false) => {
            note(shared, None);
            log(shared, format!("Deck online with {pending} change(s) waiting; updating it automatically"));
            if let Err(error) = start_deck_sync(shared.clone(), app.clone(), false, true) {
                log(shared, format!("Automatic Deck update did not start: {error}"));
            }
            false
        }
        Err(error) => {
            log(shared, format!("Automatic Deck update skipped: {error}"));
            false
        }
    }
}
