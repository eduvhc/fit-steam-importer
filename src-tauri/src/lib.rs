pub mod actions;
pub mod activity;
pub mod artwork;
pub mod bulk;
pub mod catalog;
pub mod cli;
pub mod clients;
pub mod collections;
pub mod commands;
#[cfg(windows)]
pub mod compatibility;
#[cfg(not(windows))]
#[path = "platform/compatibility.rs"]
pub mod compatibility;
pub mod copies;
pub mod covers;
pub mod crashlog;
pub mod credentials;
pub mod deck;
pub mod deck_copy;
pub mod deck_ssh;
pub mod fakes;
pub mod history;
pub mod jobs;
#[cfg(windows)]
pub mod launch;
#[cfg(not(windows))]
#[path = "platform/launch.rs"]
pub mod launch;
pub mod live;
mod platform;
pub mod report;
pub mod settings;
pub mod sgdb;
pub mod state;
pub mod steam;
pub mod steps;
pub mod system;
pub mod troubleshoot;
pub mod undo;
pub mod uninstall;
pub mod vibepollo;

pub(crate) use activity::{event, log};
use std::{
    fs,
    sync::{Arc, Mutex},
};
use tauri::Manager;

pub mod error;
pub mod logging;
pub use error::AppError;

pub type Result<T> = std::result::Result<T, AppError>;

pub trait Text<T> {
    fn text(self) -> Result<T>;
}

impl<T, E: std::fmt::Display> Text<T> for std::result::Result<T, E> {
    fn text(self) -> Result<T> {
        self.map_err(|error| AppError::Message(error.to_string()))
    }
}

pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work).await.text()?
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub use commands::uninstall::{forget_game, uninstall_context, uninstall_plan};
pub use commands::{
    artwork::steam_grid,
    deck::{DeckPlan, deck_apply, deck_files, deck_plan},
};
pub(crate) use commands::{artwork::*, collections::*, deck::*, library::*};
pub use jobs::*;
pub use state::*;

#[cfg(windows)]
fn focus_existing(identifier: &str, title: &str) -> bool {
    use windows_sys::Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError},
        System::Threading::CreateMutexW,
        UI::WindowsAndMessaging::{FindWindowW, IsIconic, SW_RESTORE, SetForegroundWindow, ShowWindow},
    };
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    // The release identifier keeps the original name; a test build with another identifier gets its own.
    let name = wide(&format!("Local\\FitSteamImporter.Single{}", identifier.strip_prefix("local.fit.steamimporter").unwrap_or(identifier)));
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if mutex.is_null() || GetLastError() != ERROR_ALREADY_EXISTS {
            return false;
        }
        let title = wide(title);
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        if !window.is_null() {
            if IsIconic(window) != 0 {
                ShowWindow(window, SW_RESTORE);
            }
            SetForegroundWindow(window);
        }
        true
    }
}

pub fn run() {
    crashlog::install();
    logging::install();
    let context = tauri::generate_context!();
    let identifier = context.config().identifier.clone();
    #[cfg(windows)]
    let title = context.config().product_name.clone().unwrap_or_default();
    #[cfg(not(windows))]
    let Some(_instance) = platform::instance(&identifier) else { return };
    #[cfg(windows)]
    if focus_existing(&identifier, &title) {
        return;
    }
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .setup(|app| {
            let dir = app.path().app_local_data_dir()?;
            fs::create_dir_all(&dir)?;
            let state = app.state::<Shared>();
            let mut running = state.lock().text()?;
            settings::load(&dir);
            running.view.log = activity::load(&dir.join("activity.json"));
            running.deck = fs::read(dir.join("deck.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
            running.deck_skipped = fs::read(dir.join("deck-skipped.json")).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
            running.data_dir = Some(dir);
            drop(running);
            live::start(app.handle().clone());
            Ok(())
        })
        .manage(Arc::new(Mutex::new(Running::default())))
        .manage(live::Live::default())
        .manage(commands::updates::Pending::default())
        .invoke_handler(commands::handler())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let shared = window.state::<Shared>().inner().clone();
                match state::close_requested(&shared) {
                    state::CloseChoice::Now => {}
                    state::CloseChoice::AlreadyAsking => {
                        api.prevent_close();
                        let _ = window.set_focus();
                    }
                    state::CloseChoice::Ask => {
                        api.prevent_close();
                        use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
                        let window = window.clone();
                        window
                            .dialog()
                            .message("Fit is still working. Closing now can leave a Steam or Vibepollo change half done.")
                            .title("Close Fit Steam Importer?")
                            .kind(MessageDialogKind::Warning)
                            .buttons(MessageDialogButtons::OkCancelCustom("Close anyway".into(), "Keep open".into()))
                            .show(move |close| {
                                state::close_answered(&shared, close);
                                if close {
                                    let _ = window.destroy();
                                }
                            });
                    }
                }
            }
        })
        .run(context)
        .unwrap_or_else(|error| {
            crashlog::record(&format!("Fit Steam Importer could not start: {error}"));
            std::process::exit(1)
        });
}

#[cfg(test)]
mod grid_tests {
    use super::*;
    use std::{path::PathBuf, thread};

    fn closes_within(shared: &Shared, limit: std::time::Duration) -> state::CloseChoice {
        let started = std::time::Instant::now();
        let choice = state::close_requested(shared);
        assert!(started.elapsed() < limit, "the close decision took {:?}", started.elapsed());
        choice
    }

    #[test]
    fn close_right_after_startup_is_immediate() {
        let shared: Shared = Arc::new(Mutex::new(Running::default()));
        assert_eq!(closes_within(&shared, std::time::Duration::from_secs(2)), state::CloseChoice::Now);
    }

    #[test]
    fn close_during_and_after_a_scan_is_immediate() {
        let shared: Shared = Arc::new(Mutex::new(Running::default()));
        let (release, wait) = std::sync::mpsc::channel::<()>();
        let (done, finished) = std::sync::mpsc::channel::<()>();
        state::spawn_job(
            &shared,
            |running| {
                running.read_only_job = true;
                Ok(())
            },
            move |_, ()| {
                let _ = wait.recv();
                let _ = done.send(());
                0
            },
        )
        .unwrap();
        assert!(shared.lock().unwrap().view.busy);
        assert_eq!(closes_within(&shared, std::time::Duration::from_secs(2)), state::CloseChoice::Now, "a scan only reads, so it must not hold the close");
        release.send(()).unwrap();
        finished.recv().unwrap();
        for _ in 0..200 {
            if !shared.lock().unwrap().view.busy {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(5));
        }
        let running = shared.lock().unwrap();
        assert!(!running.view.busy && !running.read_only_job, "the scan must release busy and the read-only flag");
        drop(running);
        assert_eq!(closes_within(&shared, std::time::Duration::from_secs(2)), state::CloseChoice::Now);
    }

    #[test]
    fn close_while_watchers_run_is_immediate() {
        let shared: Shared = Arc::new(Mutex::new(Running::default()));
        let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
        let watchers: Vec<_> = (0..3)
            .map(|_| {
                let (shared, stop) = (shared.clone(), stop.clone());
                thread::spawn(move || {
                    while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                        if let Ok(mut running) = shared.lock() {
                            running.view.steam_running = Some(!running.view.steam_running.unwrap_or(false));
                        }
                        thread::sleep(std::time::Duration::from_millis(1));
                    }
                })
            })
            .collect();
        for _ in 0..20 {
            assert_eq!(closes_within(&shared, std::time::Duration::from_secs(2)), state::CloseChoice::Now);
        }
        stop.store(true, std::sync::atomic::Ordering::Relaxed);
        for watcher in watchers {
            watcher.join().unwrap();
        }
    }

    #[test]
    fn close_during_a_change_asks_once_and_never_ignores() {
        let shared: Shared = Arc::new(Mutex::new(Running::default()));
        let (release, wait) = std::sync::mpsc::channel::<()>();
        state::spawn_job(
            &shared,
            |_| Ok(()),
            move |_, ()| {
                let _ = wait.recv();
                0
            },
        )
        .unwrap();
        assert_eq!(state::close_requested(&shared), state::CloseChoice::Ask);
        assert_eq!(state::close_requested(&shared), state::CloseChoice::AlreadyAsking, "a second request must not stack or dismiss the question");
        state::close_answered(&shared, false);
        assert_eq!(state::close_requested(&shared), state::CloseChoice::Ask, "after Keep open, the next close asks again");
        state::close_answered(&shared, true);
        release.send(()).unwrap();
    }

    #[test]
    fn deck_status_ignores_path_case_and_slashes() {
        let keys: std::collections::BTreeSet<String> = ["D:\\Games\\AC Black Flag Resynced\\ACBlackFlag.exe".to_owned()].into();
        assert!(super::on_deck(&keys, "D:/Games/ac black flag resynced/ACBlackFlag.exe"));
        assert!(!super::on_deck(&keys, "D:\\Games\\Hades\\x64\\Hades.exe"));
    }

    #[test]
    fn busy_is_cleared_even_when_a_job_panics() {
        let shared: Shared = Arc::new(Mutex::new(Running::default()));
        shared.lock().unwrap().view.busy = true;
        let worker = shared.clone();
        let result = thread::spawn(move || {
            let _busy = BusyGuard(worker.clone());
            worker.lock().unwrap().view.progress = Some(Progress::default());
            panic!("boom");
        })
        .join();
        assert!(result.is_err());
        let running = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(!running.view.busy && running.view.progress.is_none());
        assert_eq!(running.view.outcome, Some(1));
        drop(running);
        let finished: Shared = Arc::new(Mutex::new(Running::default()));
        finished.lock().unwrap().view.busy = true;
        let worker = finished.clone();
        thread::spawn(move || {
            let _busy = BusyGuard(worker.clone());
            worker.lock().unwrap().view.outcome = Some(0);
        })
        .join()
        .unwrap();
        assert_eq!(finished.lock().unwrap().view.outcome, Some(0));
        assert!(!finished.lock().unwrap().view.busy);
    }

    #[test]
    fn the_last_known_grid_is_used_while_steam_restarts() {
        let mut cached = None;
        assert_eq!(remember_grid(None, &mut cached), None);
        let grid = PathBuf::from(r"C:\Steam\userdata\1\config\grid");
        assert_eq!(remember_grid(Some(grid.clone()), &mut cached), Some(grid.clone()));
        assert_eq!(remember_grid(None, &mut cached), Some(grid.clone()));
        let other = PathBuf::from(r"C:\Steam\userdata\2\config\grid");
        assert_eq!(remember_grid(Some(other.clone()), &mut cached), Some(other));
    }
}
