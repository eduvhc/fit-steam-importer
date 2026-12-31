//! The Steam Deck "Set up connection" sheet: password, Find my Deck, Use a key instead and Trust the new key.
use crate::deck_ssh::{self, Auth, Connection};
use crate::*;
use serde::Serialize;
use tauri::State;

#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub(crate) struct DeckSignIn {
    auth: settings::DeckAuth,
    has_password: bool,
    has_key: bool,
}

fn data_dir(state: &State<'_, Shared>) -> Result<std::path::PathBuf> {
    state.lock().text()?.data_dir.clone().ok_or_else(|| "The app data folder is not ready.".into())
}

fn set_auth(dir: &std::path::Path, auth: settings::DeckAuth) -> Result<()> {
    settings::save(dir, settings::Settings { deck_auth: auth, ..settings::current() }).map(|_| ())
}

#[tauri::command]
pub(crate) fn deck_sign_in(state: State<'_, Shared>) -> Result<DeckSignIn> {
    let dir = data_dir(&state)?;
    Ok(DeckSignIn { auth: settings::current().deck_auth, has_password: deck_ssh::has_password(), has_key: dir.join(deck_ssh::KEY_FILE).exists() })
}

/// Saves the password in the system credential store only, and signs in with it from now on.
#[tauri::command]
pub(crate) fn deck_save_password(password: String, state: State<'_, Shared>) -> Result<()> {
    let dir = data_dir(&state)?;
    deck_ssh::save_password(&settings::current().deck_user, &password)?;
    set_auth(&dir, settings::DeckAuth::Password)
}

#[tauri::command]
pub(crate) fn deck_forget_password(state: State<'_, Shared>) -> Result<()> {
    let dir = data_dir(&state)?;
    deck_ssh::forget_password()?;
    if settings::current().deck_auth == settings::DeckAuth::Password {
        set_auth(&dir, settings::DeckAuth::Agent)?;
    }
    Ok(())
}

#[tauri::command]
pub(crate) fn deck_use_agent(state: State<'_, Shared>) -> Result<()> {
    set_auth(&data_dir(&state)?, settings::DeckAuth::Agent)
}

#[tauri::command]
pub(crate) async fn deck_find() -> Result<Option<String>> {
    blocking(|| Ok(deck_ssh::discover(std::time::Duration::from_secs(4)))).await
}

/// Creates Fit's key, installs it on the Deck with the saved password once, checks it, then signs in with it.
#[tauri::command]
pub(crate) async fn deck_use_key(state: State<'_, Shared>) -> Result<()> {
    let dir = data_dir(&state)?;
    blocking(move || {
        let current = settings::current();
        if !deck_ssh::has_password() {
            return Err("Save the Deck password first; Fit needs it once to install the key.".into());
        }
        let password = Connection::new(&current.deck_user, &current.deck_host, Auth::Password(deck_ssh::CREDENTIAL.into()), Some(&dir))?;
        deck_ssh::use_key(&password, &dir.join(deck_ssh::KEY_FILE)).map_err(|error| steps::sentence(&error))?;
        set_auth(&dir, settings::DeckAuth::Key)
    })
    .await
}

/// Forgets the Deck's old host key, so the next connection trusts the new one.
#[tauri::command]
pub(crate) fn deck_trust_host(state: State<'_, Shared>) -> Result<()> {
    let dir = data_dir(&state)?;
    deck_ssh::trust_new_key(&dir.join(deck_ssh::KNOWN_HOSTS), &settings::current().deck_host, 22)
}

/// A quick sign-in check for the sheet: one command, one plain answer.
#[tauri::command]
pub(crate) async fn deck_check() -> Result<String> {
    blocking(|| {
        let current = settings::current();
        let connection = Connection::from_settings(&current.deck_user, &current.deck_host)?;
        let reply = connection.run("echo ok", &[]).map_err(|error| steps::sentence(&error))?;
        if String::from_utf8_lossy(&reply).trim() != "ok" {
            return Err("The Deck answered, but not as expected.".into());
        }
        Ok(format!("Connected to {} as {}.", current.deck_host, current.deck_user))
    })
    .await
}
