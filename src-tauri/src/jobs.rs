use crate::*;
use std::{
    fs,
    path::{Path, PathBuf},
    thread,
};

pub(crate) fn confirmed_test(game: &mut Game, history: &mut history::History, state: &Shared) -> Result<()> {
    history.invalidate(game)?;
    game.status = "Testing launch".into();
    update(state, game.clone());
    launch::test(game, |kind| ask(state, &game.name, kind), |line| log(state, line))?;
    history.remember(game)?;
    event(state, "test-passed", Some(game), "Launch test passed", "The main menu opened and the game closed.");
    Ok(())
}

pub(crate) fn mark_vibepollo(backend: &Backend, root: &Path, state: &Shared) {
    let apps = match backend.apps() {
        Ok(apps) => apps,
        Err(error) => {
            event(state, "error", None, "Could not read Vibepollo apps", error);
            return;
        }
    };
    let Ok(mut state) = state.lock() else { return };
    for game in &mut state.view.games {
        game.vibepollo = vibepollo::status(&apps, game, root);
    }
}

pub(crate) fn check_synced_covers(backend: &Backend, root: &Path, steam: &steam::Steam, catalog: &catalog::Catalog, state: &Shared) {
    let games = state.lock().map_or_default(|running| running.view.games.clone());
    let problems = if backend.vibepollo.signed_in() && !backend.read_only {
        backend.vibepollo.connect().and_then(|mut api| vibepollo::repair_covers(api.as_mut(), root, steam, catalog, &games, false, state)).unwrap_or_else(|error| {
            log(state, format!("Vibepollo covers · {error}"));
            Vec::new()
        })
    } else {
        backend.apps().map_or_default(|apps| vibepollo::cover_problems(&apps)).into_iter().map(|(id, reason)| (id, format!("{reason}. Sign in to Vibepollo so Fit can fix it."))).collect()
    };
    let Ok(mut running) = state.lock() else { return };
    for game in &mut running.view.games {
        game.cover_issue = game.app_id.and_then(|id| problems.iter().find(|(problem, _)| *problem == id).map(|(_, issue)| issue.clone()));
    }
}

pub(crate) fn load_steam_library(backend: &Backend, root: &Path, steam: &steam::Steam, catalog: &catalog::Catalog, state: &Shared) {
    let library = steam.library_apps();
    log(state, format!("Steam library · {} installed game(s)", library.len()));
    let apps = backend.apps().ok();
    let games: Vec<Game> = library
        .into_iter()
        .map(|app| {
            let mut game = Game::library(app);
            game.vibepollo = apps.as_ref().and_then(|apps| vibepollo::status(apps, &game, root));
            let id = game.app_id.unwrap_or_default();
            game.cover = ["library_600x900_2x.jpg", "library_600x900.jpg", "library_capsule.jpg"]
                .iter()
                .filter_map(|name| steam.library_asset(id, &[name]).and_then(|file| fs::read(file).ok()))
                .find(|bytes| covers::inspect(bytes).is_ok())
                .and_then(|bytes| catalog::thumbnail(&bytes));
            update(state, game.clone());
            game
        })
        .collect();
    for mut game in games.into_iter().filter(|game| game.cover.is_none()) {
        game.cover = game.app_id.and_then(|id| catalog.portrait(id).ok()).and_then(|bytes| catalog::thumbnail(&bytes));
        if game.cover.is_some() {
            update(state, game);
        }
    }
}

const STEAM_WAIT: u32 = 12;

pub(crate) fn backoff(attempt: u32) -> std::time::Duration {
    std::time::Duration::from_secs((2u64 << attempt.min(3)).min(15))
}

pub(crate) fn wait_for_steam<T>(state: &Shared, mut pause: impl FnMut(u32), mut locate: impl FnMut() -> Result<T>) -> Result<T> {
    let mut attempt = 0;
    let found = loop {
        match locate() {
            Err(error) if error.starts_with("Sign in to Steam") && attempt < STEAM_WAIT => {
                if let Ok(mut running) = state.lock() {
                    running.view.waiting = true;
                }
                pause(attempt);
                attempt += 1;
            }
            other => break other,
        }
    };
    if let Ok(mut running) = state.lock() {
        running.view.waiting = false;
    }
    found
}

struct Release<'a>(&'a Shared, bool);

impl Drop for Release<'_> {
    fn drop(&mut self) {
        if let Ok(mut running) = self.0.lock()
            && let Some(held) = running.held.take()
            && !self.1
        {
            running.view.games = held;
        }
    }
}

pub fn run_job(backend: &Backend, root: PathBuf, action: &str, restart: bool, only: Option<&[String]>, history_path: PathBuf, state: &Shared) -> Result<i32> {
    let mut release = Release(state, false);
    let steam = wait_for_steam(state, |attempt| thread::sleep(backoff(attempt)), || backend.steam.locate())?;
    {
        let mut running = state.lock().text()?;
        if action == "scan" {
            running.held = Some(std::mem::take(&mut running.view.games));
        }
        running.steam_vdf = Some(steam.shortcuts.clone());
        running.root = Some(root.clone());
    }
    log(state, format!("Games folder\n{}", root.display()));
    log(state, format!("Steam shortcut file\n{}", steam.shortcuts.display()));
    let installed = steam.installed()?;
    let catalog = backend.catalog();
    let mut history = history::History::load(&history_path)?;
    let grid = steam.shortcuts.parent().ok_or("Missing Steam config folder.")?.join("grid");
    let present = |mut game: Game| {
        if history.passed(&game) && (game.store_id.is_some() || game.shortcut_id.is_some()) {
            if game.shortcut_id.is_none() {
                game.status = "Ready to add".into();
            }
            game.note = "Main menu confirmed".into();
        }
        game
    };
    let games = catalog.discover(&root, &grid, &installed, |game| update(state, present(game)));
    release.1 = true;
    mark_vibepollo(backend, &root, state);
    if action == "scan" {
        load_steam_library(backend, &root, &steam, &catalog, state);
        check_synced_covers(backend, &root, &steam, &catalog, state);
    }
    let games: Vec<Game> = games.into_iter().filter(|game| only.is_none_or(|keys| keys.contains(&game.key()))).collect();
    for game in &games {
        let launcher = if game.target.as_os_str().is_empty() { &game.folder } else { &game.target };
        let presented = present(game.clone());
        log(state, format!("{} · {}\n{}\n{}", game.name, presented.status, launcher.display(), presented.note).trim_end());
    }
    let total = log_summary(state, &games, &history);
    if action == "scan" || total == 0 {
        return Ok(0);
    }
    if action == "import" && steam.running()? && !restart {
        return Err("Exit Steam first, or allow Fit to restart it when no games are running.".into());
    }
    let mut passed = Vec::new();
    for mut game in games.into_iter().filter(|game| game.store_id.is_some()) {
        let tested = (|| {
            if history.passed(&game) {
                log(state, format!("Using the confirmed launch test for {}.", game.name));
            } else {
                confirmed_test(&mut game, &mut history, state)?;
            }
            game.status = "Finding artwork".into();
            update(state, game.clone());
            let images = catalog.artwork(game.store_id.ok_or("Missing Steam Store ID.")?, &game.name)?;
            log(state, format!("{} · Retrieved {} artwork files", game.name, images.len()));
            Ok::<_, String>(images)
        })();
        match tested {
            Ok(images) => {
                game.status = "Ready to add".into();
                game.note = "Main menu confirmed".into();
                update(state, game.clone());
                passed.push((game, images));
            }
            Err(error) => {
                event(state, if error.starts_with("Test stopped.") { "skipped" } else { "test-failed" }, Some(&game), "Not added to Steam", error.clone());
                game.status = "Needs review".into();
                game.note = error.clone();
                update(state, game);
                if error.starts_with("Test stopped.") {
                    return Ok(1);
                }
            }
        }
    }
    if action == "import" && !passed.is_empty() {
        commit_passed(&steam, &passed, restart, state)?;
    }
    Ok(i32::from(passed.len() != total))
}

fn log_summary(state: &Shared, games: &[Game], history: &history::History) -> usize {
    let ready = games.iter().filter(|game| game.store_id.is_some() && history.passed(game)).count();
    let total = games.iter().filter(|game| game.store_id.is_some()).count();
    let existing = games.iter().filter(|game| game.status == "In Steam").count();
    let review = games.len() - total - existing;
    log(state, format!("{} to test, {ready} ready to add, {existing} in Steam, {review} need review.", total - ready));
    total
}

fn commit_passed(steam: &steam::Steam, passed: &[(Game, Vec<catalog::Art>)], restart: bool, state: &Shared) -> Result<()> {
    let running = steam.running()?;
    if running {
        if !restart {
            return Err("Steam opened during testing. Close it before importing.".into());
        }
        log(state, "Closing idle Steam to save the shortcuts…");
        steam.stop_idle()?;
    }
    let result = steam.commit(passed);
    if running {
        steam.restart()?;
        log(state, "Restarted Steam.");
    }
    let added = result?;
    for (game, _) in passed.iter().filter(|(game, _)| added.contains(&game.name)) {
        let mut game = game.clone();
        game.shortcut_id = Some(steam::shortcut_id(&game));
        game.status = "In Steam".into();
        game.note = "Launch checked and artwork saved".into();
        update(state, game);
    }
    for (game, _) in passed.iter().filter(|(game, _)| added.contains(&game.name)) {
        event(state, "steam-added", Some(game), "Added to Steam", "Shortcut and artwork saved.");
    }
    Ok(())
}

pub fn apply_plan(backend: &Backend, root: &Path, plan: &bulk::Plan, add: bool, restart: bool, history_path: &Path, shared: &Shared) -> bool {
    let total = plan.total();
    let verb = if add { "Adding" } else { "Removing" };
    let mut failed = false;
    if !plan.steam.is_empty() {
        set_progress(shared, &format!("{verb} {} Steam", if add { "to" } else { "from" }), plan.steam.first(), 0, total);
        let keys: Vec<String> = plan.steam.iter().map(Game::key).collect();
        let result = if add {
            run_job(backend, root.to_owned(), "import", restart, Some(&keys), history_path.to_owned(), shared).map(|outcome| failed |= outcome != 0)
        } else {
            actions::remove_shortcuts(&plan.steam, restart, shared)
        };
        if let Err(error) = result {
            failed = true;
            event(shared, "error", None, "Steam was not changed", error);
        }
    }
    if !plan.vibepollo.is_empty() {
        let label = format!("{verb} {} Vibepollo", if add { "to" } else { "from" });
        let prepared = (|| {
            let steam = backend.steam.locate()?;
            let grid = steam_grid(&steam)?;
            Ok::<_, String>((steam, grid, backend.vibepollo.connect()?))
        })();
        match prepared {
            Ok((steam, grid, mut api)) => {
                let catalog = backend.catalog();
                for (index, game) in plan.vibepollo.iter().enumerate() {
                    set_progress(shared, &label, Some(game), plan.steam.len() + index, total);
                    if let Err(error) = vibepollo::change(api.as_mut(), std::slice::from_ref(game), add, vibepollo::Library { root, steam: &steam, catalog: &catalog, state: shared }, &grid) {
                        failed = true;
                        event(shared, "error", Some(game), "Vibepollo was not changed", error);
                    }
                }
            }
            Err(error) => {
                failed = true;
                event(shared, "error", None, "Vibepollo was not changed", error);
            }
        }
    }
    set_progress(shared, "Refreshing library", None, total, total);
    if plan.steam.is_empty() {
        mark_vibepollo(backend, root, shared);
    } else if let Err(error) = run_job(backend, root.to_owned(), "scan", restart, None, history_path.to_owned(), shared) {
        event(shared, "error", None, "Scan stopped", error);
    }
    failed
}

#[cfg(test)]
mod wait_tests {
    use super::*;

    #[test]
    fn backoff_grows_and_caps() {
        let seconds: Vec<u64> = (0..6).map(|attempt| backoff(attempt).as_secs()).collect();
        assert_eq!(seconds, [2, 4, 8, 15, 15, 15]);
    }

    #[test]
    fn waits_until_steam_is_signed_in() {
        let state = Shared::default();
        state.lock().unwrap().view.games.push(Game::review("Kept".into(), String::new()));
        let mut calls = 0;
        let mut pauses = Vec::new();
        let found = wait_for_steam(
            &state,
            |attempt| {
                assert!(state.lock().unwrap().view.waiting);
                pauses.push(attempt);
            },
            || {
                calls += 1;
                if calls < 3 { Err("Sign in to Steam first so Fit can identify the account.".into()) } else { Ok(7) }
            },
        );
        assert_eq!(found, Ok(7));
        assert_eq!(pauses, [0, 1]);
        let running = state.lock().unwrap();
        assert!(!running.view.waiting);
        assert_eq!(running.view.games.len(), 1);
    }

    #[test]
    fn other_errors_and_timeouts_stop_waiting() {
        let state = Shared::default();
        let mut pauses = 0;
        assert!(wait_for_steam::<()>(&state, |_| pauses += 1, || Err("Windows Steam is not installed for this user.".into())).is_err());
        assert_eq!(pauses, 0);
        assert!(wait_for_steam::<()>(&state, |_| pauses += 1, || Err("Sign in to Steam first.".into())).is_err());
        assert_eq!(pauses, STEAM_WAIT);
        assert!(!state.lock().unwrap().view.waiting);
    }
}
