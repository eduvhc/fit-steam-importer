#![allow(clippy::too_many_arguments, clippy::type_complexity)]
pub mod actions;
pub mod collections;
pub mod deck;
pub mod deck_ssh;
pub mod steps;
pub mod uninstall;
pub mod artwork;
pub mod sgdb;
pub mod settings;
pub mod bulk;
pub mod activity;
pub mod credentials;
pub mod compatibility;
pub mod covers;
pub mod catalog;
pub mod clients;
pub mod history;
pub mod launch;
pub mod steam;
pub mod vibepollo;
pub mod system;
pub mod fakes;
pub mod cli;
pub mod crashlog;
pub mod commands;
pub mod jobs;
pub mod state;
pub mod live;
pub mod undo;
pub mod updates;
pub mod report;
pub mod troubleshoot;

use std::{fs, sync::{Arc, Mutex}};
use tauri::Manager;
pub(crate) use activity::{event, log};

pub type Result<T> = std::result::Result<T, String>;

pub trait Text<T> {
    fn text(self) -> Result<T>;
}

impl<T, E: std::fmt::Display> Text<T> for std::result::Result<T, E> {
    fn text(self) -> Result<T> { self.map_err(|error| error.to_string()) }
}

pub(crate) async fn blocking<T: Send + 'static>(work: impl FnOnce() -> Result<T> + Send + 'static) -> Result<T> {
    tauri::async_runtime::spawn_blocking(work).await.text()?
}

pub(crate) fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub use state::*;
pub use jobs::*;
pub(crate) use commands::{artwork::*, clients::*, collections::*, deck::*, library::*, settings::*, uninstall::*, vibepollo::*};
pub use commands::uninstall::{forget_game, uninstall_context, uninstall_plan};
pub use commands::{artwork::steam_grid, deck::{deck_apply, deck_files, deck_plan, DeckPlan}};

fn focus_existing() -> bool {
    use windows_sys::Win32::{Foundation::{GetLastError, ERROR_ALREADY_EXISTS}, System::Threading::CreateMutexW, UI::WindowsAndMessaging::{FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE}};
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let name = wide("Local\\FitSteamImporter.Single");
    unsafe {
        let mutex = CreateMutexW(std::ptr::null(), 0, name.as_ptr());
        if mutex.is_null() || GetLastError() != ERROR_ALREADY_EXISTS { return false; }
        let title = wide("Fit Steam Importer");
        let window = FindWindowW(std::ptr::null(), title.as_ptr());
        if !window.is_null() {
            if IsIconic(window) != 0 { ShowWindow(window, SW_RESTORE); }
            SetForegroundWindow(window);
        }
        true
    }
}

pub fn run() {
    crashlog::install();
    if focus_existing() { return; }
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
        .invoke_handler(tauri::generate_handler![actions::menu_state, actions::test_game, actions::remove_admin_flag, actions::open_folder, actions::select_executable, actions::rename_game, actions::record_activity, hero_art, snapshot, begin_job, bulk_job, vibepollo_account, clients_list, clients_update, clients_preset, clients_unpair, get_settings, save_settings, integrations, restart_steam, vibepollo_test, vibepollo_force_sync, regenerate_covers,
            fix_game_cover, open_location, vibepollo_sign_in, vibepollo_sign_out, deck_test, deck_sync, deck_cancel, deck_last_run, uninstall_preview, uninstall_game, deck_exclusions, deck_exclude, collections_view, collections_save, collections_sync_pc, sgdb_save_key, sgdb_test, sgdb_remove_key, sgdb_search, artwork_options, apply_artwork, apply_artwork_file, reset_artwork, set_logo_position, clear_activity, open_debug_log, answer_prompt, undo_removal, inspect_drop, commands::deck_setup::deck_sign_in, commands::deck_setup::deck_save_password, commands::deck_setup::deck_forget_password, commands::deck_setup::deck_use_agent, commands::deck_setup::deck_find, commands::deck_setup::deck_use_key, commands::deck_setup::deck_trust_host, commands::deck_setup::deck_check, commands::support::troubleshoot_items, commands::support::troubleshoot_check, commands::support::troubleshoot_fix, commands::support::report_preview, commands::support::report_save, commands::support::report_open, commands::support::open_link, updates::update_check, updates::update_install])
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let state = window.state::<Shared>();
                if state.lock().is_ok_and(|state| state.view.busy) {
                    api.prevent_close();
                    use tauri_plugin_dialog::{DialogExt, MessageDialogButtons, MessageDialogKind};
                    let window = window.clone();
                    window.dialog().message("Fit is still working. Closing now can leave a Steam or Vibepollo change half done.")
                        .title("Close Fit Steam Importer?")
                        .kind(MessageDialogKind::Warning)
                        .buttons(MessageDialogButtons::OkCancelCustom("Close anyway".into(), "Keep open".into()))
                        .show(move |close| if close { let _ = window.destroy(); });
                }
            }
        })
        .run(tauri::generate_context!())
        .unwrap_or_else(|error| { crashlog::record(&format!("Fit Steam Importer could not start: {error}")); std::process::exit(1) });
}

#[cfg(test)]
mod grid_tests {
    use std::{path::PathBuf, thread};
    use super::*;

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
        }).join();
        assert!(result.is_err());
        let running = shared.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        assert!(!running.view.busy && running.view.progress.is_none());
        assert_eq!(running.view.outcome, Some(1));
        drop(running);
        let finished: Shared = Arc::new(Mutex::new(Running::default()));
        finished.lock().unwrap().view.busy = true;
        let worker = finished.clone();
        thread::spawn(move || { let _busy = BusyGuard(worker.clone()); worker.lock().unwrap().view.outcome = Some(0); }).join().unwrap();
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

