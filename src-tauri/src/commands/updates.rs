//! In-place updates. The signed NSIS installer runs quietly in update mode (no wizard), replaces
//! the program files under %LOCALAPPDATA%\Programs and relaunches Fit. User data lives in
//! %LOCALAPPDATA%\<identifier>, which the installer never touches.
use crate::{Result, Shared, Text};
use serde::Serialize;
use std::sync::Mutex;
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_updater::{Update, UpdaterExt};

#[derive(Serialize, specta::Type)]
pub struct Available {
    pub version: String,
    pub current: String,
}

#[derive(Clone, Serialize, specta::Type)]
#[serde(rename = "UpdateProgress")]
pub struct Progress {
    pub done: u64,
    pub total: Option<u64>,
}

/// A verified download waiting for Restart to update.
#[derive(Default)]
pub struct Pending(Mutex<Option<(Update, Vec<u8>)>>);

async fn find(app: &AppHandle) -> Result<Option<Update>> {
    app.updater().text()?.check().await.text()
}

/// Asks the release feed whether a newer Fit exists. Returns None when Fit is up to date.
#[tauri::command]
pub(crate) async fn update_check(app: AppHandle) -> Result<Option<Available>> {
    Ok(find(&app).await?.map(|update| Available { version: update.version, current: update.current_version }))
}

/// Downloads and verifies the update in the background, reporting progress. Nothing is installed.
#[tauri::command]
pub(crate) async fn update_download(app: AppHandle, state: State<'_, Shared>, progress: Channel<Progress>) -> Result<String> {
    let Some(update) = find(&app).await? else { return Err("Fit is already up to date.".into()) };
    let version = update.version.clone();
    crate::log(&state, format!("Downloading Fit {version}"));
    let mut done = 0u64;
    let bytes = update
        .download(
            |chunk, total| {
                done += chunk as u64;
                let _ = progress.send(Progress { done, total });
            },
            || {},
        )
        .await
        .map_err(|error| {
            crate::log(&state, format!("Update download failed: {error}"));
            error
        })
        .text()?;
    *app.state::<Pending>().0.lock().text()? = Some((update, bytes));
    crate::log(&state, format!("Fit {version} is downloaded and verified"));
    Ok(version)
}

/// Runs the downloaded installer quietly. It closes Fit, swaps the program files and relaunches.
/// On any failure Fit keeps running the current version.
#[tauri::command]
pub(crate) async fn update_install(app: AppHandle, state: State<'_, Shared>) -> Result<()> {
    if state.lock().text()?.view.busy {
        return Err(crate::AppError::Busy("Wait for the current operation to finish, then restart to update.".into()));
    }
    let Some((update, bytes)) = app.state::<Pending>().0.lock().text()?.take() else { return Err("Download the update first.".into()) };
    crate::log(&state, format!("Updating Fit from {} to {} (quiet, in place)", update.current_version, update.version));
    update
        .install(bytes)
        .map_err(|error| {
            crate::log(&state, format!("Update install failed: {error}"));
            error
        })
        .text()?;
    app.restart();
}

/// This area's commands, routed here by their name prefix (see `commands::handler`).
pub(crate) fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![update_check, update_download, update_install]
}

#[cfg(test)]
mod tests {
    #[test]
    fn updates_are_quiet_per_user_and_relaunch() {
        let config: serde_json::Value = serde_json::from_str(include_str!("../../tauri.conf.json")).unwrap();
        let updater = &config["plugins"]["updater"];
        assert_eq!(updater["windows"]["installMode"], "quiet", "no installer wizard on update");
        assert!(updater["windows"]["installerArgs"].as_array().unwrap().iter().any(|arg| arg == "/R"), "the installer relaunches Fit");
        let nsis = &config["bundle"]["windows"]["nsis"];
        assert!(nsis["installMode"].is_null() || nsis["installMode"] == "currentUser", "a quiet install cannot ask for admin, so it must stay per user");
        assert_ne!(config["identifier"], config["productName"], "user data and program files live in different folders");
    }
}
