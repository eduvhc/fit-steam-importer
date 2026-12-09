use crate::*;
use std::thread;
use tauri::State;

#[tauri::command]
pub(crate) async fn vibepollo_test() -> Result<String> {
    blocking(|| vibepollo::connection().map(|count| format!("Connected · {count} apps"))).await
}

#[tauri::command]
pub(crate) async fn vibepollo_force_sync(state: State<'_, Shared>) -> Result<()> {
    let shared = state.inner().clone();
    blocking(move || {
        vibepollo::force_sync()?;
        event(&shared, "info", None, "Vibepollo Steam sync requested", "Vibepollo re-reads the Steam library in the background.");
        Ok(())
    }).await
}

#[tauri::command]
pub(crate) fn regenerate_covers(state: State<'_, Shared>) -> Result<()> {
    if credentials::load().is_none() { return Err(vibepollo::SIGN_IN.into()); }
    let shared = state.inner().clone();
    let (root, games) = {
        let mut running = shared.lock().text()?;
        if running.view.busy { return Err("Wait for the current operation to finish.".into()); }
        let root = running.root.clone().ok_or("Scan the games folder first.")?;
        running.view.busy = true;
        running.view.outcome = None;
        (root, running.view.games.clone())
    };
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        set_progress(&shared, "Regenerating covers", None, 0, 1);
        let result = (|| {
            let backend = Backend::real()?;
            let steam = backend.steam.locate()?;
            let mut api = backend.vibepollo.connect()?;
            vibepollo::repair_covers(api.as_mut(), &root, &steam, &backend.catalog(), &games, true, &shared)
        })();
        let failed = result.is_err();
        if let Err(error) = result { event(&shared, "error", None, "Covers were not regenerated", error); }
        if let Ok(mut running) = shared.lock() {
            running.view.busy = false;
            running.view.progress = None;
            running.view.outcome = Some(i32::from(failed));
        }
    });
    Ok(())
}

#[tauri::command]
pub(crate) fn vibepollo_account() -> Option<String> {
    credentials::load().map(|(username, _)| username)
}

#[tauri::command]
pub(crate) async fn vibepollo_sign_in(username: String, password: String, state: State<'_, Shared>) -> Result<()> {
    let username = username.trim().to_owned();
    if username.is_empty() || password.is_empty() { return Err("Enter the Vibepollo web UI user name and password.".into()); }
    let shared = state.inner().clone();
    blocking(move || {
        vibepollo::Api::sign_in(vibepollo::Api::BASE, &username, &password)?;
        credentials::save(&username, &password)?;
        event(&shared, "info", None, "Signed in to Vibepollo", format!("Saved in Windows Credential Manager as {username}."));
        if let Some(root) = shared.lock().ok().and_then(|running| running.root.clone()) { mark_vibepollo(&Backend::real()?, &root, &shared); }
        Ok(())
    }).await
}

#[tauri::command]
pub(crate) fn vibepollo_sign_out(state: State<'_, Shared>) -> Result<()> {
    credentials::delete()?;
    event(&state, "info", None, "Signed out of Vibepollo", "The saved sign-in was removed from Windows Credential Manager.");
    Ok(())
}


#[tauri::command]
pub(crate) fn fix_game_cover(key: String, state: State<'_, Shared>) -> Result<()> {
    if credentials::load().is_none() { return Err(vibepollo::SIGN_IN.into()); }
    let shared = state.inner().clone();
    let game = find_game(&shared, &key)?;
    let (root, games) = {
        let mut running = shared.lock().text()?;
        if running.view.busy { return Err("Wait for the current operation to finish.".into()); }
        let root = running.root.clone().ok_or("Scan the games folder first.")?;
        running.view.busy = true;
        running.view.outcome = None;
        (root, running.view.games.clone())
    };
    let grid = known_grid(&shared);
    thread::spawn(move || {
        let _busy = BusyGuard(shared.clone());
        set_progress(&shared, &format!("Fixing the cover of {}", game.name), Some(&game), 0, 2);
        let result = fix_one_cover(&shared, &root, &games, &game, grid.as_deref());
        let failed = result.is_err();
        match result {
            Ok(remaining) => {
                if let Ok(mut running) = shared.lock() {
                    for item in running.view.games.iter_mut().filter(|item| item.key() == game.key()) {
                        item.cover_issue = item.app_id.and_then(|id| remaining.iter().find(|(problem, _)| *problem == id).map(|(_, issue)| issue.clone()));
                    }
                }
            }
            Err(error) => event(&shared, "error", Some(&game), "Cover not fixed", error),
        }
        if let Ok(mut running) = shared.lock() {
            running.view.busy = false;
            running.view.progress = None;
            running.view.outcome = Some(i32::from(failed));
        }
    });
    Ok(())
}

fn fix_one_cover(shared: &Shared, root: &std::path::Path, games: &[Game], game: &Game, grid: Option<&std::path::Path>) -> Result<Vec<(u32, String)>> {
    let backend = Backend::real()?;
    let steam = backend.steam.locate()?;
    let mut api = backend.vibepollo.connect()?;
    let remaining = vibepollo::repair_game_cover(api.as_mut(), root, &steam, &backend.catalog(), games, game, shared)?;
    set_progress(shared, &format!("Checking Steam artwork for {}", game.name), Some(game), 1, 2);
    let document = vibepollo::apps(api.as_mut())?;
    let refreshed = match (grid, vibepollo::game_cover_path(&document, game, root)) {
        (Some(grid), Some(cover)) => vibepollo::refresh_grid_capsule(grid, game, &cover)?,
        _ => None,
    };
    if let Some(file) = &refreshed { event(shared, "cover", Some(game), "Steam capsule restored", format!("The Steam capsule was missing or broken, so Fit copied the Vibepollo cover to {}.", file.display())); }
    if remaining.is_empty() && refreshed.is_none() && !recent_cover_event(shared, game) {
        event(shared, "info", Some(game), "Cover checked", "Vibepollo's cover and the Steam capsule are fine; nothing needed fixing.");
    }
    Ok(remaining)
}

fn recent_cover_event(shared: &Shared, game: &Game) -> bool {
    let key = game.key();
    shared.lock().ok().is_some_and(|running| running.view.log.iter().rev().take(5).any(|entry| entry.kind == "cover" && entry.game.as_deref() == Some(key.as_str()) && entry.time + 30 >= now()))
}
