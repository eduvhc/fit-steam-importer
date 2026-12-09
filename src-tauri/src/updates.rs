use crate::{Result, Shared, Text};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize)]
pub struct Available {
    pub version: String,
    pub current: String,
}

/// Asks the release feed whether a newer Fit exists. Returns None when Fit is up to date.
#[tauri::command]
pub(crate) async fn update_check(app: AppHandle) -> Result<Option<Available>> {
    let update = app.updater().text()?.check().await.text()?;
    Ok(update.map(|update| Available { version: update.version, current: update.current_version }))
}

/// Downloads and runs the signed installer, then restarts Fit.
#[tauri::command]
pub(crate) async fn update_install(app: AppHandle, state: State<'_, Shared>) -> Result<()> {
    if state.lock().text()?.view.busy { return Err("Wait for the current operation to finish, then restart to update.".into()); }
    let Some(update) = app.updater().text()?.check().await.text()? else { return Err("Fit is already up to date.".into()) };
    crate::log(&state, format!("Updating Fit from {} to {}", update.current_version, update.version));
    update.download_and_install(|_, _| {}, || {}).await.text()?;
    app.restart();
}
