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
    sync::atomic::{AtomicBool, AtomicU8, Ordering},
};

const FILE: &str = "deck-copies.json";
pub const COLLECTION: &str = "On the Deck";
static CHECKING: AtomicBool = AtomicBool::new(false);
static SENDING: AtomicBool = AtomicBool::new(false);
/// The tile setting the Deck's tiles were last put in step with (0: not yet since Fit started).
static TILED: AtomicU8 = AtomicU8::new(0);

/// A game Fit keeps on the Deck.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The folder under ~/Games/Fit.
    pub name: String,
    /// The game's name, which its tile on the Deck carries.
    pub title: String,
    /// How the copy starts; set only while every file is on the Deck, so a tile never starts half a game.
    pub launch: Option<deck_copy::Launch>,
    /// An update of a complete copy started and has not finished: some files may be new and some
    /// old, so the copy does not play until the update is done, even after Fit or the PC stopped.
    pub updating: bool,
}

/// Folders in ~/Games/Fit that no kept game owns: left when Fit stopped between forgetting a copy
/// and deleting its files. Fit owns that folder, so they are removed.
pub fn orphans<'a>(on_deck: impl Iterator<Item = &'a String>, list: &BTreeMap<String, Kept>) -> Vec<String> {
    on_deck.filter(|name| !list.values().any(|kept| &kept.name == *name)).cloned().collect()
}

/// Whether a copy may play: every file is there and no update is half done.
pub fn playable(complete: bool, updating: bool) -> bool {
    complete && !updating
}

/// Deletes leftover folders (see `orphans`). Never while a send runs.
fn clean_orphans(shared: &Shared, remote: &SshRemote, listing: &BTreeMap<String, deck_copy::Remote>, list: &BTreeMap<String, Kept>) {
    if SENDING.load(Ordering::SeqCst) {
        return;
    }
    for name in orphans(listing.keys(), list) {
        match remote.remove_game(&name) {
            Ok(()) => log(shared, format!("Removed {name} from the Deck: a copy Fit no longer keeps, left by an interrupted removal")),
            Err(error) => log(shared, format!("Could not remove the leftover copy {name} from the Deck: {error}")),
        }
    }
}

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Stored {
    /// Fit 1.1.0 kept only the folder name.
    Name(String),
    Kept(Kept),
}

/// Games to keep on the Deck, by game key.
pub fn wanted(dir: &Path) -> BTreeMap<String, Kept> {
    let stored: BTreeMap<String, Stored> = std::fs::read(dir.join(FILE)).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    stored
        .into_iter()
        .map(|(key, value)| {
            let kept = match value {
                Stored::Name(name) => Kept { name, ..Kept::default() },
                Stored::Kept(kept) => kept,
            };
            (key, kept)
        })
        .collect()
}

fn save(dir: &Path, list: &BTreeMap<String, Kept>) -> Result<()> {
    system::write_atomic(&dir.join(FILE), &serde_json::to_vec_pretty(list).text()?)
}

/// Complete copies by title, for the Deck sync when a copy shares the streaming tile.
pub fn local_tiles(dir: &Path) -> BTreeMap<String, deck_copy::Launch> {
    wanted(dir).into_values().filter_map(|kept| Some((kept.title, kept.launch?))).collect()
}

fn tile_mode() -> u8 {
    match settings::current().deck_copy_tile {
        settings::DeckCopyTile::Shared => 1,
        settings::DeckCopyTile::Separate => 2,
    }
}

/// Puts the Deck's tiles in step with the copies (see `deck_copy::tiles`): its shortcuts, Proton
/// and the copy tiles' artwork. The caller holds `steps::Active`. Returns whether Steam needs a restart.
fn retile(files: &dyn deck::Files, home: &str, user: &str, list: &BTreeMap<String, Kept>) -> Result<bool> {
    let mode = tile_mode();
    let base = format!(".local/share/Steam/userdata/{user}/config");
    let path = format!("{base}/shortcuts.vdf");
    let entries = deck::parse_shortcuts(&files.read(&path)?.unwrap_or_default())?;
    let wants: Vec<deck_copy::TileWant> = list
        .values()
        .map(|kept| deck_copy::TileWant {
            game: kept.name.clone(),
            title: if kept.title.is_empty() { kept.name.clone() } else { kept.title.clone() },
            launch: kept.launch.clone(),
            collection: COLLECTION.into(),
        })
        .collect();
    let config = commands::deck::deck_config();
    let host = std::cell::OnceCell::new();
    let stream = |title: &str| -> Option<deck_copy::Launch> {
        let host = host.get_or_init(|| deck::host(files, &config).ok()).as_ref()?;
        let fields = deck::shortcut(&deck::Wanted { title: title.into(), steam: false, art: Vec::new() }, host, &config.stream, &config.local_collection);
        let get = |name: &str| {
            fields.iter().find(|(key, _)| key == name).and_then(|(_, node)| match node {
                deck::Node::Str(text) => Some(text.clone()),
                _ => None,
            })
        };
        Some(deck_copy::Launch { exe: get("Exe")?, start: get("StartDir")?, args: get("LaunchOptions")? })
    };
    let plan = deck_copy::tiles(&entries, home, &wants, mode == 1, &stream);
    let mut changed = false;
    let placed = plan.entries.as_ref().unwrap_or(&entries);
    if let Some(next) = &plan.entries {
        files.write(&path, &deck::write_shortcuts(next))?;
        changed = true;
    }
    // Copy tiles of their own get the streaming tile's artwork, under their own app ID.
    for fields in placed.iter().filter(|fields| fields.iter().any(|(key, node)| key == "DevkitGameID" && *node == deck::Node::Str(deck_copy::MARKER.into()))) {
        let id = fields.iter().find_map(|(key, node)| match (key.as_str(), node) {
            ("appid", deck::Node::Int(id)) => Some(*id),
            _ => None,
        });
        let title = fields.iter().find_map(|(key, node)| match (key.as_str(), node) {
            ("AppName", deck::Node::Str(text)) => Some(text.clone()),
            _ => None,
        });
        if let (Some(id), Some(title)) = (id, title) {
            let stream = deck::appid(&title);
            files.shell(&format!(
                "cd {}/grid 2>/dev/null && for f in {stream}p.* {stream}.* {stream}_hero.* {stream}_logo.* {stream}_icon.*; do [ -e \"$f\" ] && [ ! -e \"{id}${{f#{stream}}}\" ] && cp -f \"$f\" \"{id}${{f#{stream}}}\"; done; true",
                deck::sh(&base)
            ))?;
        }
    }
    let config_path = ".local/share/Steam/config/config.vdf";
    if let Some(text) = files.read(config_path)? {
        let original = String::from_utf8_lossy(&text).into_owned();
        let mut next = original.clone();
        for id in &plan.proton_off {
            if let Some(updated) = deck_copy::uncompat(&next, *id) {
                next = updated;
            }
        }
        for id in &plan.proton_on {
            if let Some(updated) = deck_copy::compat(&next, *id) {
                next = updated;
            }
        }
        if next != original {
            files.write(config_path, next.as_bytes())?;
            changed = true;
        }
    }
    TILED.store(mode, Ordering::SeqCst);
    Ok(changed)
}

/// Puts the tiles in step when the copies or the tile setting changed since the last time.
fn retile_if_needed(shared: &Shared, files: &dyn deck::Files, list: &BTreeMap<String, Kept>, copies_changed: bool) {
    if !copies_changed && TILED.load(Ordering::SeqCst) == tile_mode() {
        return;
    }
    let Ok(_active) = steps::Active::claim() else { return };
    let result = SshRemote::new(files).home().and_then(|home| {
        let user = deck::user_id(files)?;
        retile(files, &home, &user, list)
    });
    match result {
        Ok(true) => restart_steam(shared),
        Ok(false) => {}
        Err(error) => log(shared, format!("Could not update the Deck's tiles for copied games: {error}")),
    }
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
    let mut list = wanted(dir);
    if list.is_empty() {
        if let Ok(mut running) = shared.lock() {
            running.copies.clear();
        }
        // Once per start (and when the tile setting changes), so tiles of removed copies go too.
        if TILED.load(Ordering::SeqCst) != tile_mode()
            && !SENDING.load(Ordering::SeqCst)
            && let Ok(files) = Backend::real().and_then(|backend| deck_files(&backend))
        {
            retile_if_needed(shared, files.as_ref(), &list, false);
            let remote = SshRemote::new(files.as_ref());
            if let Ok(bytes) = remote.listing() {
                clean_orphans(shared, &remote, &deck_copy::parse_listing(&bytes), &list);
            }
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
        clean_orphans(shared, &remote, &listing, &list);
        let free = remote.free()?;
        let home = remote.home()?;
        let mut behind = Vec::new();
        let mut copies_changed = false;
        let keys: Vec<String> = list.keys().cloned().collect();
        for key in &keys {
            let name = list[key].name.clone();
            let name = &name;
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
                    let complete = local.keys().all(|rel| on_deck.files.contains_key(rel)) && on_deck.parts.is_empty();
                    let kept = list.get_mut(key).expect("listed above");
                    // A complete copy plays, even an older version; a half copy or half update never does.
                    let launch = if playable(complete, kept.updating) { source(&game).ok().map(|source| deck_copy::launch(&home, name, &source.exe, &source.start, &source.args)) } else { None };
                    if kept.launch != launch || kept.title != game.name {
                        kept.launch = launch;
                        kept.title.clone_from(&game.name);
                        copies_changed = true;
                    }
                    if plan.done() {
                        state("synced", "", &base)
                    } else {
                        behind.push(key.clone());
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
        if copies_changed {
            save(dir, &list)?;
        }
        retile_if_needed(shared, files.as_ref(), &list, copies_changed);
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
        let name = deck_copy::folder_name(&source.folder)?;
        let kept = list.entry(key.clone()).or_default();
        if kept.name != name {
            *kept = Kept::default();
        }
        kept.name = name;
        kept.title.clone_from(&source.title);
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
            let name = list[&source.key].name.clone();
            match send_one(&shared, &dir, source, &name) {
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
fn send_one(shared: &Shared, dir: &Path, source: &Source, name: &str) -> Result<bool> {
    let backend = Backend::real()?;
    let files = deck_files(&backend)?;
    let remote = SshRemote::new(files.as_ref());
    let home = remote.home()?;
    let user = deck::user_id(files.as_ref())?;
    let tile = deck_copy::shortcut(&home, name, &source.title, &source.exe, &source.start, &source.args, COLLECTION);
    let appid = match &tile[0].1 {
        deck::Node::Int(id) => *id,
        _ => 0,
    };
    if remote.running(name, appid)? {
        set(shared, &source.key, state("waiting", format!("{} is running on the Deck. Fit updates it when it closes.", source.title), &get(shared, &source.key)));
        return Ok(false);
    }
    let on_deck = deck_copy::parse_listing(&remote.listing()?).remove(name).unwrap_or_default();
    // Before any file of a playable copy changes, its tile stops playing it, and that is saved
    // first: if Fit or the PC stops halfway, the tile streams until the update is finished.
    let local = deck_copy::local(&source.folder)?;
    if !deck_copy::plan(&local, &on_deck).done() {
        let mut list = wanted(dir);
        if let Some(kept) = list.get_mut(&source.key)
            && (kept.launch.is_some() || !kept.updating)
        {
            kept.updating = true;
            let had_tile = kept.launch.take().is_some();
            save(dir, &list)?;
            if had_tile && retile(files.as_ref(), &home, &user, &list)? {
                restart_steam(shared);
            }
        }
    }
    let free = remote.free()?;
    // The Deck stays awake while it copies; the lock ends by itself afterwards.
    match files.shell(&deck_copy::keep_awake_script()) {
        Ok(out) if out.trim() == "awake" => {}
        Ok(_) | Err(_) => log(shared, "Could not keep the Deck awake while copying; if it sleeps, the copy continues when it wakes".to_owned()),
    }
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
    // Every file is there and checked: the copy can play.
    let mut kept_games = wanted(dir);
    if let Some(kept) = kept_games.get_mut(&source.key) {
        kept.updating = false;
        kept.launch = Some(deck_copy::launch(&home, name, &source.exe, &source.start, &source.args));
        kept.title.clone_from(&source.title);
    }
    save(dir, &kept_games)?;
    let restart = retile(files.as_ref(), &home, &user, &kept_games)?;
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
    let name = wanted(dir).get(key).map(|kept| kept.name.clone()).ok_or("This game has no copy on the Deck.")?;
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
    let kept = list.get(key).cloned().ok_or("This game has no copy on the Deck.")?;
    let name = kept.name.clone();
    let backend = Backend::real()?;
    let files = deck_files(&backend)?;
    let remote = SshRemote::new(files.as_ref());
    let home = remote.home()?;
    let user = deck::user_id(files.as_ref())?;
    let title = game_of(shared, key).map_or_else(|| if kept.title.is_empty() { name.clone() } else { kept.title.clone() }, |game| game.name);
    // The tile first, so it never points at a folder that is gone: it streams again, or goes.
    list.remove(key);
    let changed = retile(files.as_ref(), &home, &user, &list)?;
    save(dir, &list)?;
    remote.remove_game(&name)?;
    if let Ok(mut running) = shared.lock() {
        running.copies.remove(key);
    }
    if changed {
        restart_steam(shared);
    }
    event(
        shared,
        "deck",
        game_of(shared, key).as_ref(),
        format!("{title} was removed from the Deck"),
        "The copy is gone and the space is free again. Its tile streams from the PC again, or is gone if the game does not stream.",
    );
    Ok(())
}

#[cfg(test)]
mod recovery_tests {
    use super::*;

    fn kept(name: &str) -> Kept {
        Kept { name: name.into(), ..Kept::default() }
    }

    #[test]
    fn a_folder_left_by_an_interrupted_removal_is_an_orphan() {
        let list = BTreeMap::from([("k1".to_owned(), kept("Hades")), ("k2".to_owned(), kept("Celeste"))]);
        let on_deck = ["Hades".to_owned(), "Old Game".to_owned(), "Celeste".to_owned()];
        assert_eq!(orphans(on_deck.iter(), &list), vec!["Old Game".to_owned()]);
        assert_eq!(orphans(on_deck.iter(), &BTreeMap::new()).len(), 3, "nothing kept: every folder goes");
    }

    #[test]
    fn a_half_done_update_never_plays_even_when_every_file_is_there() {
        assert!(playable(true, false));
        assert!(!playable(true, true), "Fit stopped mid-update: old and new files mixed");
        assert!(!playable(false, false));
    }

    #[test]
    fn the_updating_mark_survives_a_restart_and_old_files_still_load() {
        let dir = std::env::temp_dir().join(format!("fit-kept-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(FILE), r#"{"old":"Hades","new":{"name":"Celeste","title":"Celeste","launch":null,"updating":true}}"#).unwrap();
        let list = wanted(&dir);
        assert_eq!(list["old"], kept("Hades"));
        assert!(list["new"].updating);
        save(&dir, &list).unwrap();
        assert_eq!(wanted(&dir), list);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
