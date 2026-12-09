use crate::*;
use tauri::State;

#[tauri::command]
pub(crate) async fn clients_list() -> Result<Vec<clients::Client>> {
    blocking(clients::list).await
}

#[tauri::command]
pub(crate) async fn clients_update(change: clients::Change, state: State<'_, Shared>) -> Result<Vec<clients::Client>> {
    let shared = state.inner().clone();
    blocking(move || {
        clients::update(&change)?;
        log(&shared, format!("Vibepollo client {} updated", change.uuid));
        clients::list()
    }).await
}

#[tauri::command]
pub(crate) async fn clients_preset(uuid: String, preset: String, state: State<'_, Shared>) -> Result<Vec<clients::Client>> {
    let shared = state.inner().clone();
    blocking(move || {
        let perm = clients::preset(&preset)?;
        clients::update(&clients::Change { uuid: uuid.clone(), perm: Some(perm), ..clients::Change::default() })?;
        log(&shared, format!("Vibepollo client {uuid} set to the {preset} preset"));
        clients::list()
    }).await
}

#[tauri::command]
pub(crate) async fn clients_unpair(uuid: String, state: State<'_, Shared>) -> Result<Vec<clients::Client>> {
    let shared = state.inner().clone();
    blocking(move || {
        clients::unpair(&uuid)?;
        event(&shared, "info", None, "Vibepollo client unpaired", format!("Client {uuid} must pair again before it can stream."));
        clients::list()
    }).await
}

