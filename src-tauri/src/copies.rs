//! Send to Deck, around the copy engine in `deck_copy`: which games have a copy, their live state,
//! checking them against the Deck and sending them one after another.
//!
//! The list of games to keep on the Deck is saved before a copy starts, so a copy cut short by a
//! dropped link, Fit closing or the PC shutting down is picked up again the next time the Deck is
//! online (automatically when Sync the Deck automatically is on).
use crate::deck_copy::{self, CopyState, Deck as _, SshRemote};
use crate::*;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

const FILE: &str = "deck-copies.json";
pub const COLLECTION: &str = "On the Deck";
static CHECKING: AtomicBool = AtomicBool::new(false);
static SENDING: AtomicBool = AtomicBool::new(false);

/// Games to keep on the Deck: game key to the folder name on the Deck.
pub fn wanted(dir: &Path) -> BTreeMap<String, String> {
    std::fs::read(dir.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
}

fn save(dir: &Path, list: &BTreeMap<String, String>) -> Result<()> {
    system::write_atomic(&dir.join(FILE), &serde_json::to_vec_pretty(list).text()?)
}

fn set(shared: &Shared, key: &str, state: CopyState) {
    if let Ok(mut running) = shared.lock() {
        running.copies.insert(key.to_owned(), state);
    }
}

fn get(shared: &Shared, key: &str) -> CopyState {
    shared.lock().ok().and_then(|running| running.copies.get(key).cloned()).unwrap_or_default()
}

fn state(name: &str, note: impl Into<String>, from: &CopyState) -> CopyState {
    CopyState { state: name.into(), note: note.into(), ..from.clone() }
}

/// What Fit needs to copy a game: its folder, and its executable and start folder inside it.
pub struct Source {
    pub key: String,
    pub title: String,
    pub folder: PathBuf,
    pub exe: String,
    pub start: String,
    pub args: String,
}

pub fn source(game: &Game) -> Result<Source> {
    if game.app_id.is_some() {
        return Err("Steam games already copy to the Deck through Steam itself (Install on the Deck, with local network transfer).".into());
    }
    if game.target.as_os_str().is_empty() || game.folder.as_os_str().is_empty() {
        return Err(format!("Choose the executable of {} first.", game.name).into());
    }
    let exe = game.target.strip_prefix(&game.folder).map_err(|_| format!("{} starts from outside its folder, so it cannot be copied on its own.", game.name))?;
    let start = game.cwd.strip_prefix(&game.folder).map_or_default(|path| path.to_string_lossy().replace('\\', "/"));
    Ok(Source { key: game.key(), title: game.name.clone(), folder: game.folder.clone(), exe: exe.to_string_lossy().replace('\\', "/"), start, args: game.args.join(" ") })
}

fn game_of(shared: &Shared, key: &str) -> Option<Game> {
    let running = shared.lock().ok()?;
    // While a scan runs, the games on screen are held aside and view.games fills up again.
    running.held.iter().flatten().chain(&running.view.games).find(|game| game.key() == key).cloned()
}

/// Checks every copy against the Deck in one round trip. With `resume`, copies that are behind are sent.
pub fn check(shared: &Shared, dir: &Path, resume: bool) {
    let list = wanted(dir);
    if list.is_empty() {
        if let Ok(mut running) = shared.lock() {
            running.copies.clear();
        }
        return;
    }
    if SENDING.load(Ordering::SeqCst) || CHECKING.swap(true, Ordering::SeqCst) {
        return;
    }
    let result = (|| -> Result<Vec<String>> {
        let backend = Backend::real()?;
        let files = deck_files(&backend)?;
        let remote = SshRemote::new(files.as_ref());
        let listing = deck_copy::parse_listing(&remote.listing()?);
        let free = remote.free()?;
        let mut behind = Vec::new();
        for (key, name) in &list {
            let before = get(shared, key);
            let Some(game) = game_of(shared, key) else {
                set(shared, key, CopyState { free, ..state("missing", "This game is no longer on the PC. Remove the copy to free the space.", &before) });
                continue;
            };
            let on_deck = listing.get(name).cloned().unwrap_or_default();
            let next = match deck_copy::local(&game.folder) {
                Ok(local) => {
                    let plan = deck_copy::plan(&local, &on_deck);
                    let base = CopyState { total: plan.total, pending: plan.to_send, done: 0, free, ..CopyState::default() };
                    if plan.done() {
                        state("synced", "", &base)
                    } else {
                        behind.push(key.clone());
                        let complete = local.keys().all(|rel| on_deck.files.contains_key(rel)) && on_deck.parts.is_empty();
                        state(
                            "outdated",
                            if on_deck.bytes() == 0 {
                                "Not copied yet"
                            } else if complete {
                                "Changed on the PC"
                            } else {
                                "Not fully copied yet"
                            },
                            &base,
                        )
                    }
                }
                Err(error) => state("failed", error.to_string(), &before),
            };
            // A send that started meanwhile owns the state; this check's view is already out of date.
            if SENDING.load(Ordering::SeqCst) {
                return Ok(Vec::new());
            }
            set(shared, key, next);
        }
        Ok(behind)
    })();
    CHECKING.store(false, Ordering::SeqCst);
    match result {
        Ok(behind) if resume && !behind.is_empty() => {
            log(shared, format!("{} copy(ies) on the Deck are behind; sending the rest", behind.len()));
            let _ = start_send(shared.clone(), dir.to_owned(), behind);
        }
        Ok(_) => {}
        Err(_) if SENDING.load(Ordering::SeqCst) => {}
        Err(error) => offline(shared, &plain_error(&error.to_string())),
    }
}

/// Marks every copy as waiting, keeping what was last known, when the Deck cannot be reached.
pub fn offline(shared: &Shared, note: &str) {
    if let Ok(mut running) = shared.lock() {
        for copy in running.copies.values_mut().filter(|copy| copy.state != "copying") {
            copy.state = "waiting".into();
            copy.note = note.into();
        }
    }
}

pub fn sending() -> bool {
    SENDING.load(Ordering::SeqCst)
}

/// Sends the given games to the Deck one after another in the background.
pub fn start_send(shared: Shared, dir: PathBuf, keys: Vec<String>) -> Result<()> {
    if SENDING.load(Ordering::SeqCst) {
        return Err("A game is already being sent to the Deck.".into());
    }
    let active = steps::Active::claim()?;
    let mut list = wanted(&dir);
    let mut sources = Vec::new();
    for key in &keys {
        let Some(game) = game_of(&shared, key) else {
            let count = shared.lock().map_or_default(|running| (running.view.games.len(), running.held.as_ref().map(Vec::len)));
            tracing::warn!(key, ?count, "Send to Deck: no game with this key");
            return Err("This game is no longer in the library.".into());
        };
        let source = source(&game)?;
        list.insert(key.clone(), deck_copy::folder_name(&source.folder)?);
        sources.push(source);
    }
    save(&dir, &list)?;
    if SENDING.swap(true, Ordering::SeqCst) {
        return Err("A game is already being sent to the Deck.".into());
    }
    for source in &sources {
        set(&shared, &source.key, CopyState { done: 0, pending: 0, ..state("copying", "Waiting for its turn", &get(&shared, &source.key)) });
    }
    steps::cancel_flag().store(false, Ordering::SeqCst);
    std::thread::spawn(move || {
        let _active = active;
        let mut restart = false;
        for source in &sources {
            let name = list[&source.key].clone();
            match send_one(&shared, source, &name) {
                Ok(changed) => restart |= changed,
                Err(error) if error == steps::CANCELLED => {
                    set(&shared, &source.key, state("outdated", "Stopped. What was copied is kept and the rest is sent next time.", &get(&shared, &source.key)));
                    break;
                }
                Err(error) => {
                    let text = plain_error(&error.to_string());
                    set(&shared, &source.key, state("failed", text.clone(), &get(&shared, &source.key)));
                    event(
                        &shared,
                        "error",
                        game_of(&shared, &source.key).as_ref(),
                        format!("{} was not fully copied to the Deck", source.title),
                        format!("{text} What was already copied is kept, so the next try continues from there."),
                    );
                }
            }
        }
        if restart {
            restart_steam(&shared);
        }
        SENDING.store(false, Ordering::SeqCst);
    });
    Ok(())
}

/// Brings one game's copy in step and makes sure its shortcut is there. Returns whether Steam on the Deck needs a restart.
fn send_one(shared: &Shared, source: &Source, name: &str) -> Result<bool> {
    let backend = Backend::real()?;
    let files = deck_files(&backend)?;
    let remote = SshRemote::new(files.as_ref());
    let home = remote.home()?;
    let user = deck::user_id(files.as_ref())?;
    let wanted = deck_copy::shortcut(&home, name, &source.title, &source.exe, &source.start, &source.args, COLLECTION);
    let appid = match &wanted[0].1 {
        deck::Node::Int(id) => *id,
        _ => 0,
    };
    if remote.running(name, appid)? {
        set(shared, &source.key, state("waiting", format!("{} is running on the Deck. Fit updates it when it closes.", source.title), &get(shared, &source.key)));
        return Ok(false);
    }
    let on_deck = deck_copy::parse_listing(&remote.listing()?).remove(name).unwrap_or_default();
    let free = remote.free()?;
    let started = std::time::Instant::now();
    let mut last = std::time::Instant::now();
    let base = CopyState { free, ..get(shared, &source.key) };
    let sent = deck_copy::send(&remote, &source.folder, name, &source.title, &on_deck, &mut |done, total| {
        if steps::cancel_flag().load(Ordering::SeqCst) {
            return Err(steps::CANCELLED.into());
        }
        if done == total {
            set(shared, &source.key, CopyState { state: "copying".into(), done, pending: total, total: base.total.max(total), note: "Checking that every file arrived intact".into(), ..base.clone() });
        } else if last.elapsed().as_millis() >= 250 {
            last = std::time::Instant::now();
            let speed = done as f64 / started.elapsed().as_secs_f64().max(0.001);
            let left = if speed > 0.0 { ((total - done.min(total)) as f64 / speed) as u64 } else { 0 };
            set(
                shared,
                &source.key,
                CopyState {
                    state: "copying".into(),
                    done,
                    pending: total,
                    total: base.total.max(total),
                    note: format!("{}/s · about {} left", steps::bytes(speed as u64), minutes(left)),
                    ..base.clone()
                },
            );
        }
        Ok(())
    })?;
    let restart = place(files.as_ref(), &home, &user, name, &source.title, Some(wanted))?;
    let total = deck_copy::local(&source.folder).map_or(base.total, |local| local.values().map(|entry| entry.size).sum());
    set(shared, &source.key, CopyState { state: "synced".into(), total, pending: 0, done: 0, free: remote.free().unwrap_or(free), note: String::new() });
    if sent > 0 || restart {
        event(
            shared,
            "deck",
            game_of(shared, &source.key).as_ref(),
            format!("{} is on the Deck", source.title),
            format!("Sent {} in {}. It plays on the Deck itself, with Proton, from the {COLLECTION} collection.", steps::bytes(sent), minutes(started.elapsed().as_secs())),
        );
    }
    Ok(restart)
}

fn minutes(seconds: u64) -> String {
    match seconds {
        0..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", seconds.div_ceil(60)),
        _ => format!("{} h {} min", seconds / 3600, (seconds % 3600) / 60),
    }
}

/// Writes or removes the copy's shortcut, artwork and Proton setting. Returns whether anything changed.
fn place(files: &dyn deck::Files, home: &str, user: &str, name: &str, title: &str, wanted: Option<deck::Fields>) -> Result<bool> {
    let base = format!(".local/share/Steam/userdata/{user}/config");
    let path = format!("{base}/shortcuts.vdf");
    let entries = deck::parse_shortcuts(&files.read(&path)?.unwrap_or_default())?;
    let appid = wanted.as_ref().and_then(|fields| match fields[0].1 {
        deck::Node::Int(id) => Some(id),
        _ => None,
    });
    let mut changed = false;
    if let Some(next) = deck_copy::place_shortcut(&entries, home, name, wanted) {
        files.write(&path, &deck::write_shortcuts(&next))?;
        changed = true;
    }
    if let Some(id) = appid {
        let stream = deck::appid(title);
        files.shell(&format!(
            "cd {}/grid 2>/dev/null && for f in {stream}p.* {stream}.* {stream}_hero.* {stream}_logo.* {stream}_icon.*; do [ -e \"$f\" ] && [ ! -e \"{id}${{f#{stream}}}\" ] && cp -f \"$f\" \"{id}${{f#{stream}}}\"; done; true",
            deck::sh(&base)
        ))?;
        let config = ".local/share/Steam/config/config.vdf";
        if let Some(text) = files.read(config)?
            && let Some(next) = deck_copy::compat(&String::from_utf8_lossy(&text), id)
        {
            files.write(config, next.as_bytes())?;
            changed = true;
        }
    }
    Ok(changed)
}

fn restart_steam(shared: &Shared) {
    let result = Backend::real().and_then(|backend| deck_files(&backend)).and_then(|files| {
        if deck::game_running(files.as_ref())? {
            log(shared, "Copied games are on the Deck; a game is running there, so Steam shows them after it restarts");
            return Ok(());
        }
        files.shell("pkill -KILL -x steam || true").map(|_| ())
    });
    if let Err(error) = result {
        log(shared, format!("Could not restart Steam on the Deck: {error}"));
    }
}

/// Reads every file of a copy on the Deck and compares it with the PC by SHA-256. Files that differ
/// are deleted on the Deck and sent again. Catches damage the quick check cannot see (same size and time).
pub fn verify_all(shared: &Shared, dir: &Path, key: &str) -> Result<usize> {
    if SENDING.load(Ordering::SeqCst) {
        return Err("Wait for the copy that is running to finish first.".into());
    }
    let name = wanted(dir).get(key).cloned().ok_or("This game has no copy on the Deck.")?;
    let game = game_of(shared, key).ok_or("This game is no longer in the library.")?;
    let before = get(shared, key);
    set(shared, key, state("copying", "Checking every file on the Deck against the PC", &CopyState { done: 0, pending: 0, ..before.clone() }));
    let result = (|| -> Result<Vec<String>> {
        let _active = steps::Active::claim()?;
        let backend = Backend::real()?;
        let files = deck_files(&backend)?;
        let remote = SshRemote::new(files.as_ref());
        let rels: Vec<String> = deck_copy::local(&game.folder)?.into_keys().collect();
        deck_copy::verify(&remote, &game.folder, &name, &rels, &deck_copy::Hashes::new())
    })();
    match result {
        Ok(bad) if bad.is_empty() => {
            set(shared, key, state("synced", "", &before));
            log(shared, format!("{}: every file on the Deck matches the PC", game.name));
            Ok(0)
        }
        Ok(bad) => {
            event(shared, "warning", Some(&game), format!("{} files of {} were damaged on the Deck", bad.len(), game.name), format!("They were removed and are sent again now: {}", bad.join(", ")));
            set(shared, key, state("outdated", "Damaged files found, sending them again", &before));
            start_send(shared.clone(), dir.to_owned(), vec![key.to_owned()])?;
            Ok(bad.len())
        }
        Err(error) => {
            set(shared, key, state("failed", plain_error(&error.to_string()), &before));
            Err(error)
        }
    }
}

/// Deletes a game's copy and its shortcut from the Deck, and stops keeping it there.
pub fn remove(shared: &Shared, dir: &Path, key: &str) -> Result<()> {
    if SENDING.load(Ordering::SeqCst) {
        return Err("Wait for the copy that is running to finish, or stop it first.".into());
    }
    let _active = steps::Active::claim()?;
    let mut list = wanted(dir);
    let name = list.get(key).cloned().ok_or("This game has no copy on the Deck.")?;
    let backend = Backend::real()?;
    let files = deck_files(&backend)?;
    let remote = SshRemote::new(files.as_ref());
    let home = remote.home()?;
    let user = deck::user_id(files.as_ref())?;
    let title = game_of(shared, key).map_or_else(|| name.clone(), |game| game.name);
    let changed = place(files.as_ref(), &home, &user, &name, &title, None)?;
    remote.remove_game(&name)?;
    list.remove(key);
    save(dir, &list)?;
    if let Ok(mut running) = shared.lock() {
        running.copies.remove(key);
    }
    if changed {
        restart_steam(shared);
    }
    event(shared, "deck", game_of(shared, key).as_ref(), format!("{title} was removed from the Deck"), "The copy and its shortcut are gone; the space is free again. The streaming shortcut stays.");
    Ok(())
}
