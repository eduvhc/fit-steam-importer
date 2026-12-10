use crate::*;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{Arc, Mutex, mpsc},
    thread,
};

#[derive(Clone)]
pub struct Backend {
    pub steam: Arc<dyn system::SteamFinder>,
    pub web: Arc<dyn system::Web>,
    pub vault: Arc<dyn system::Vault>,
    pub vibepollo: Arc<dyn system::Vibepollo>,
    pub deck: Arc<dyn system::Deck>,
    pub apps_json: PathBuf,
    pub read_only: bool,
}

impl Backend {
    pub fn real() -> Result<Self> {
        let vault: Arc<dyn system::Vault> = Arc::new(system::WindowsVault);
        Ok(Self {
            steam: Arc::new(system::RegistrySteam),
            web: Arc::new(system::HttpWeb::new()?),
            vibepollo: Arc::new(system::StoredVibepollo { vault: vault.clone() }),
            vault,
            deck: Arc::new(system::SshDeck),
            apps_json: PathBuf::from(vibepollo::APPS),
            read_only: false,
        })
    }

    pub fn catalog(&self) -> catalog::Catalog {
        catalog::Catalog::with(self.web.clone()).with_vault(self.vault.clone())
    }

    pub fn apps(&self) -> Result<serde_json::Value> {
        vibepollo::current_apps_with(self.vibepollo.as_ref(), &self.apps_json)
    }
}

#[derive(Clone, Serialize, specta::Type)]
pub struct Game {
    pub name: String,
    pub target: PathBuf,
    pub folder: PathBuf,
    pub status: String,
    pub note: String,
    pub cover: Option<String>,
    pub shortcut_id: Option<u32>,
    #[serde(skip)]
    pub cwd: PathBuf,
    pub store_id: Option<u32>,
    #[serde(skip)]
    pub args: Vec<String>,
    #[serde(skip)]
    pub steam_options: Option<String>,
    pub app_id: Option<u32>,
    pub vibepollo: Option<&'static str>,
    pub cover_issue: Option<String>,
    pub deck: bool,
    pub deck_excluded: bool,
    /// The game's copy on the Deck (Send to Deck), when it has one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deck_copy: Option<crate::deck_copy::CopyState>,
}

impl Game {
    pub fn new(name: String, target: PathBuf, cwd: PathBuf, store_id: u32, args: Vec<String>) -> Self {
        Self { status: "Ready to test".into(), cwd, store_id: Some(store_id), args, ..Self::review(name, String::new()) }.with_target(target)
    }

    pub fn with_target(mut self, target: PathBuf) -> Self {
        self.target = target;
        self
    }

    pub fn library(app: steam::LibraryApp) -> Self {
        Self { status: "Steam game".into(), app_id: Some(app.id), folder: app.install_dir.clone(), cwd: app.install_dir, ..Self::review(app.name, String::new()) }
    }

    pub fn key(&self) -> String {
        match self.app_id {
            Some(id) => format!("app:{id}"),
            None if self.target.as_os_str().is_empty() => self.folder.to_string_lossy().into_owned(),
            None => self.target.to_string_lossy().into_owned(),
        }
    }

    pub fn existing(name: String, target: PathBuf, cover: Option<String>, id: u32) -> Self {
        Self { status: "In Steam".into(), cover, shortcut_id: Some(id), ..Self::review(name, String::new()) }.with_target(target)
    }

    pub fn review(name: String, note: String) -> Self {
        Self {
            steam_options: None,
            folder: PathBuf::new(),
            name,
            target: PathBuf::new(),
            status: "Needs review".into(),
            note,
            cover: None,
            shortcut_id: None,
            cwd: PathBuf::new(),
            store_id: None,
            args: Vec::new(),
            app_id: None,
            vibepollo: None,
            cover_issue: None,
            deck: false,
            deck_excluded: false,
            deck_copy: None,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Serialize, specta::Type)]
pub struct Prompt {
    pub kind: String,
    pub game: String,
}

#[derive(Clone, Default, PartialEq, Eq, Serialize, specta::Type)]
pub struct Progress {
    pub label: String,
    pub game: Option<String>,
    pub done: usize,
    pub total: usize,
}

#[derive(Clone, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub busy: bool,
    pub waiting: bool,
    pub progress: Option<Progress>,
    pub outcome: Option<i32>,
    pub games: Vec<Game>,
    pub log: Vec<activity::Activity>,
    pub prompt: Option<Prompt>,
    pub seq: u64,
    pub deck_online: Option<bool>,
    pub steam_running: Option<bool>,
    pub vibepollo_up: Option<bool>,
    pub network_online: Option<bool>,
    pub vibepollo_apps: Option<usize>,
    pub undo: Option<u64>,
    pub deck_note: Option<String>,
}

#[derive(Default)]
pub struct Running {
    pub view: Snapshot,
    pub answer: Option<mpsc::Sender<bool>>,
    pub steam_vdf: Option<PathBuf>,
    pub root: Option<PathBuf>,
    pub data_dir: Option<PathBuf>,
    pub grid: Option<PathBuf>,
    pub deck: std::collections::BTreeSet<String>,
    pub deck_skipped: std::collections::BTreeSet<String>,
    pub stash: crate::undo::Stash,
    pub held: Option<Vec<Game>>,
    /// The running job only reads (a scan), so closing cannot leave anything half done.
    pub read_only_job: bool,
    /// The finish-or-cancel question is on screen.
    pub asking_close: bool,
    /// Copies on the Deck by game key (Send to Deck), updated live while they are checked or sent.
    pub copies: std::collections::BTreeMap<String, crate::deck_copy::CopyState>,
}

/// What a close request does. Never "ignore": either close now or ask (once) to finish or cancel.
#[derive(Debug, PartialEq, Eq)]
pub enum CloseChoice {
    Now,
    Ask,
    AlreadyAsking,
}

/// Decides a close request and logs why when it is held, so scripts and reports can say why.
pub fn close_requested(shared: &Shared) -> CloseChoice {
    let (choice, reason) = {
        let mut running = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if !running.view.busy || running.read_only_job {
            return CloseChoice::Now;
        }
        let job = running.view.progress.as_ref().map_or_else(|| "a change".to_owned(), |progress| progress.label.clone());
        if running.asking_close {
            (CloseChoice::AlreadyAsking, format!("Close held: still asking whether to stop \"{job}\" (finish or cancel)"))
        } else {
            running.asking_close = true;
            (CloseChoice::Ask, format!("Close held: \"{job}\" is changing Steam, Vibepollo or the Deck; asked to finish or cancel"))
        }
    };
    crate::activity::log(shared, reason);
    choice
}

/// The finish-or-cancel question was answered.
pub fn close_answered(shared: &Shared, close: bool) {
    if let Ok(mut running) = shared.lock() {
        running.asking_close = false;
    }
    crate::activity::log(shared, if close { "Close: closing anyway on request" } else { "Close: kept open to finish the change" });
}

pub type Shared = Arc<Mutex<Running>>;

pub(crate) fn update(state: &Shared, game: Game) {
    let Ok(mut state) = state.lock() else { return };
    if let Some(row) = state.view.games.iter_mut().find(|row| row.folder == game.folder && row.target == game.target && row.name == game.name) {
        *row = game;
    } else {
        state.view.games.push(game);
    }
}

pub(crate) fn ask(state: &Shared, game: &str, kind: &str) -> Result<bool> {
    let (sender, receiver) = mpsc::channel();
    {
        let mut state = state.lock().text()?;
        state.view.prompt = Some(Prompt { kind: kind.into(), game: game.into() });
        state.answer = Some(sender);
    }
    receiver.recv().map_err(|_| "The confirmation window closed.".into())
}

pub(crate) struct BusyGuard(pub(crate) Shared);

impl Drop for BusyGuard {
    fn drop(&mut self) {
        let panicked = thread::panicking();
        let mut running = self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        self.0.clear_poison();
        running.view.busy = false;
        running.read_only_job = false;
        running.view.progress = None;
        running.view.prompt = None;
        running.answer = None;
        if panicked || running.view.outcome.is_none() {
            running.view.outcome = Some(1);
        }
        drop(running);
        if panicked {
            event(&self.0, "error", None, "Operation stopped unexpectedly", "Fit hit an internal error. Details are in the debug log.");
        }
    }
}

/// The one way to run a background job: claim busy (or refuse), work on a thread, always release.
/// `prepare` runs under the lock and may refuse; `work` returns the outcome (0 is success).
pub(crate) fn spawn_job<T: Send + 'static>(shared: &Shared, prepare: impl FnOnce(&mut Running) -> Result<T>, work: impl FnOnce(&Shared, T) -> i32 + Send + 'static) -> Result<()> {
    let input = {
        let mut running = shared.lock().text()?;
        if running.view.busy {
            return Err(crate::AppError::busy());
        }
        let input = prepare(&mut running)?;
        running.view.busy = true;
        running.view.outcome = None;
        input
    };
    let shared = shared.clone();
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        let outcome = work(&shared, input);
        if let Ok(mut running) = shared.lock() {
            running.view.outcome = Some(outcome);
        }
    });
    Ok(())
}

pub(crate) fn set_progress(state: &Shared, label: &str, game: Option<&Game>, done: usize, total: usize) {
    if let Ok(mut running) = state.lock() {
        running.view.progress = Some(Progress { label: label.into(), game: game.map(Game::key), done, total });
    }
}
