//! The troubleshooter: the doctor's checks, one at a time, each with a plain answer and a safe fix.
use crate::{Backend, Result, collections, credentials, deck, settings, steps, vibepollo};
use serde::Serialize;
use std::{
    net::{TcpStream, ToSocketAddrs},
    path::Path,
    time::Duration,
};

pub const DOCS: &str = "https://github.com/eduvhc/fit-steam-importer/blob/main/docs/troubleshooting.md";

#[derive(Clone, Debug, Serialize, PartialEq, Eq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum State {
    Pass,
    Warn,
    Fail,
    Skip,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: &'static str,
    pub label: &'static str,
    pub state: State,
    pub detail: String,
    /// A one-click fix the UI knows: retry, redetect-steam, deck-setup, vibepollo-sign-in, clear-store-cache, repair-settings, restore-settings.
    pub fix: Option<&'static str>,
    /// The section of docs/troubleshooting.md that explains it.
    pub doc: Option<String>,
}

#[derive(Clone, Debug, Serialize, specta::Type)]
#[serde(rename = "TroubleshootItem")]
pub struct Item {
    pub id: &'static str,
    pub label: &'static str,
}

const PC: [Item; 5] = [
    Item { id: "settings", label: "Settings file" },
    Item { id: "steam", label: "Steam on this PC" },
    Item { id: "collections", label: "Collections" },
    Item { id: "vibepollo", label: "Vibepollo" },
    Item { id: "network", label: "Network and artwork sources" },
];
const DECK: [Item; 5] = [
    Item { id: "deck-found", label: "Deck on the network" },
    Item { id: "deck-ssh", label: "SSH port on the Deck" },
    Item { id: "deck-sign-in", label: "Signing in to the Deck" },
    Item { id: "deck-space", label: "Space on the Deck" },
    Item { id: "deck-steam", label: "Steam on the Deck" },
];

pub fn items(deck_enabled: bool) -> Vec<Item> {
    let mut list = PC.to_vec();
    if deck_enabled {
        list.extend(DECK.iter().cloned());
    }
    #[cfg(windows)]
    list.push(Item { id: "updates", label: "Updates" });
    list
}

#[allow(clippy::unnecessary_wraps)] // fills the optional docs link of a check
fn doc(anchor: &str) -> Option<String> {
    Some(format!("{DOCS}#{anchor}"))
}

fn label(id: &str) -> &'static str {
    PC.iter().chain(DECK.iter()).find(|item| item.id == id).map_or("Updates", |item| item.label)
}

fn verdict(id: &'static str, state: State, detail: impl Into<String>, fix: Option<&'static str>, anchor: Option<&str>) -> Check {
    Check { id, label: label(id), state, detail: detail.into(), fix, doc: anchor.and_then(doc) }
}

fn pass(id: &'static str, detail: impl Into<String>) -> Check {
    verdict(id, State::Pass, detail, None, None)
}

/// The Deck's error in the same words the sync uses.
fn deck_problem(id: &'static str, error: &str) -> Check {
    let problem = steps::friendly(error);
    let fix = if problem.title.contains("asleep") || problem.title.contains("not found") { Some("retry") } else { Some("deck-setup") };
    verdict(id, State::Fail, steps::sentence(error), fix, Some("the-deck-does-not-sync"))
}

pub fn check(backend: &Backend, dir: Option<&Path>, id: &str) -> Check {
    let current = settings::current();
    match id {
        "settings" => {
            let Some(dir) = dir else { return verdict("settings", State::Warn, "Fit's data folder is not ready yet.", Some("retry"), None) };
            let file = dir.join("settings.json");
            let broken = dir.join(format!("settings.json{}", collections::BROKEN));
            match std::fs::read(&file) {
                Err(_) => pass("settings", "Using the default settings."),
                Ok(bytes) if serde_json::from_slice::<settings::Settings>(&bytes).is_err() => verdict(
                    "settings",
                    State::Fail,
                    "The settings file is damaged, so Fit is using its defaults. Repair saves a copy of the damaged file and writes a clean one.",
                    Some("repair-settings"),
                    Some("settings-were-reset"),
                ),
                Ok(_) if broken.exists() => verdict(
                    "settings",
                    State::Warn,
                    "Fit replaced a damaged settings file earlier. A copy of the old file is kept; Restore puts it back.",
                    Some("restore-settings"),
                    Some("settings-were-reset"),
                ),
                Ok(_) => pass("settings", "Saved and readable."),
            }
        }
        "steam" => match backend.steam.locate() {
            Err(error) => verdict("steam", State::Fail, format!("{error} Install Steam or sign in to it once, then check again."), Some("redetect-steam"), Some("steam-was-not-found")),
            Ok(steam) => match steam.installed() {
                Err(error) => verdict(
                    "steam",
                    State::Fail,
                    format!("Steam's shortcuts file could not be read: {}. Fit leaves it alone; restart Steam to rebuild it.", short(&error)),
                    Some("redetect-steam"),
                    Some("steam-files-are-locked-or-damaged"),
                ),
                Ok(rows) => {
                    let locked = std::fs::metadata(&steam.shortcuts).is_ok_and(|meta| meta.permissions().readonly());
                    if locked {
                        return verdict(
                            "steam",
                            State::Warn,
                            "Steam's shortcuts file is read-only, so Fit cannot add games. Clear Read-only in its Properties.",
                            Some("redetect-steam"),
                            Some("steam-files-are-locked-or-damaged"),
                        );
                    }
                    if steam.running().unwrap_or(false) {
                        return verdict("steam", State::Pass, format!("{} shortcut(s). Steam is running; Fit waits for it to close before writing.", rows.len()), None, None);
                    }
                    pass("steam", format!("{} shortcut(s), readable and writable.", rows.len()))
                }
            },
        },
        "collections" => {
            let Some(dir) = dir else { return pass("collections", "Nothing saved yet.") };
            let file = dir.join("collections.json");
            let readable = std::fs::read(&file).map(|bytes| serde_json::from_slice::<collections::Store>(&bytes).is_ok());
            match readable {
                Err(_) => pass("collections", "No collections saved yet."),
                Ok(false) => verdict(
                    "collections",
                    State::Fail,
                    "The collections file is damaged. Fit keeps a copy and starts from an empty list the next time you change one.",
                    Some("retry"),
                    Some("collections-are-missing"),
                ),
                Ok(true) if dir.join(format!("collections.json{}", collections::BROKEN)).exists() => {
                    verdict("collections", State::Warn, "Fit replaced a damaged collections file earlier; a copy of the old one is kept in the app data folder.", None, Some("collections-are-missing"))
                }
                Ok(true) => pass("collections", "Saved and readable."),
            }
        }
        "vibepollo" => {
            if !backend.vibepollo.signed_in() {
                return verdict("vibepollo", State::Fail, "Not signed in. Sign in with your Vibepollo user name and password.", Some("vibepollo-sign-in"), Some("streaming-does-not-work"));
            }
            match backend.vibepollo.connect().and_then(|mut api| vibepollo::apps(api.as_mut())) {
                Ok(apps) => pass("vibepollo", format!("Signed in · {} app(s)", apps["apps"].as_array().map_or(0, Vec::len))),
                Err(error) if error.to_lowercase().contains("401") || error.to_lowercase().contains("unauthorized") || error.contains("Sign in") => {
                    verdict("vibepollo", State::Fail, "Vibepollo did not accept the saved password. Sign in again.", Some("vibepollo-sign-in"), Some("streaming-does-not-work"))
                }
                Err(error) if error.contains("unexpected") => {
                    verdict("vibepollo", State::Fail, "Vibepollo answered with something Fit does not understand. Update Vibepollo, then retry.", Some("retry"), Some("streaming-does-not-work"))
                }
                Err(_) => verdict("vibepollo", State::Fail, "Vibepollo is not answering. Make sure it is running on this PC, then retry.", Some("retry"), Some("streaming-does-not-work")),
            }
        }
        "network" => {
            let reply = backend.web.get("https://store.steampowered.com/api/storesearch/", &[("term", "portal".into()), ("cc", "US".into()), ("l", "english".into())], &[]);
            let sgdb = if backend.vault.load(credentials::SGDB).is_some() { " SteamGridDB key saved." } else { "" };
            match reply {
                Ok(response) if response.status == 429 => {
                    verdict("network", State::Warn, format!("The Steam store asked Fit to slow down. Covers will load again in a few minutes.{sgdb}"), Some("retry"), Some("covers-do-not-download"))
                }
                Ok(response) if (200..300).contains(&response.status) => pass("network", format!("The Steam store answers.{sgdb}")),
                Ok(response) => verdict(
                    "network",
                    State::Warn,
                    format!("The Steam store answered with error {}. Covers may be missing until it recovers.", response.status),
                    Some("retry"),
                    Some("covers-do-not-download"),
                ),
                Err(_) => verdict(
                    "network",
                    State::Fail,
                    "No internet connection, so Fit cannot download covers. Your games still work; check the connection and retry.",
                    Some("retry"),
                    Some("covers-do-not-download"),
                ),
            }
        }
        "deck-found" => {
            if current.deck_host.trim().is_empty() {
                return verdict("deck-found", State::Fail, "No Deck address yet. Open Set up connection and use Find my Deck.", Some("deck-setup"), Some("the-deck-does-not-sync"));
            }
            match (current.deck_host.as_str(), 22).to_socket_addrs().map(|mut found| found.next().is_some()) {
                Ok(true) => pass("deck-found", format!("{} answers to its name.", current.deck_host)),
                _ => verdict(
                    "deck-found",
                    State::Fail,
                    format!("{} was not found. Wake the Deck and keep it on the same network, or use Find my Deck.", current.deck_host),
                    Some("deck-setup"),
                    Some("the-deck-does-not-sync"),
                ),
            }
        }
        "deck-ssh" => {
            let open = (current.deck_host.as_str(), 22).to_socket_addrs().ok().and_then(|mut found| found.next()).map(|address| TcpStream::connect_timeout(&address, Duration::from_secs(3)));
            match open {
                Some(Ok(_)) => pass("deck-ssh", "Port 22 is open."),
                Some(Err(error)) if error.kind() == std::io::ErrorKind::ConnectionRefused => {
                    verdict("deck-ssh", State::Fail, "SSH is off on the Deck. In Desktop Mode, open Konsole and run sudo systemctl enable --now sshd.", Some("retry"), Some("the-deck-does-not-sync"))
                }
                _ => verdict("deck-ssh", State::Fail, "The Deck did not answer on port 22. Wake it and try again.", Some("retry"), Some("the-deck-does-not-sync")),
            }
        }
        "deck-sign-in" | "deck-space" | "deck-steam" => deck_check(backend, &current, id),
        _ => verdict("updates", State::Skip, "Checked by the app.", None, None),
    }
}

fn deck_check(backend: &Backend, current: &settings::Settings, id: &str) -> Check {
    let id: &'static str = match id {
        "deck-sign-in" => "deck-sign-in",
        "deck-space" => "deck-space",
        _ => "deck-steam",
    };
    let files = match backend.deck.connect(&current.deck_user, &current.deck_host).and_then(|files| files.shell("true").map(|_| files)) {
        Ok(files) => files,
        Err(error) => return if id == "deck-sign-in" { deck_problem(id, &error) } else { verdict(id, State::Skip, "Needs a working sign-in first.", None, None) },
    };
    match id {
        "deck-sign-in" => pass(id, format!("Signed in as {}.", current.deck_user)),
        "deck-space" => match files.shell("df -Pk \"$HOME\" | awk 'NR==2 {print $4}'").map(|out| out.trim().parse::<u64>()) {
            Ok(Ok(kb)) => space(kb),
            _ => verdict(id, State::Warn, "Could not read the free space on the Deck.", Some("retry"), None),
        },
        _ => match deck::user_id(files.as_ref()) {
            Ok(_) => pass(id, "Steam is installed and signed in."),
            Err(error) => verdict(id, State::Fail, format!("{error} Sign in to Steam on the Deck once, then retry."), Some("retry"), Some("the-deck-does-not-sync")),
        },
    }
}

pub fn space(free_kb: u64) -> Check {
    let text = steps::bytes(free_kb * 1024);
    match free_kb {
        kb if kb < 50 * 1024 => verdict("deck-space", State::Fail, format!("Only {text} free. Free some space on the Deck; artwork needs room."), Some("retry"), Some("the-deck-is-full")),
        kb if kb < 500 * 1024 => verdict("deck-space", State::Warn, format!("{text} free. That is enough for now, but it is getting tight."), None, Some("the-deck-is-full")),
        _ => pass("deck-space", format!("{text} free.")),
    }
}

fn short(error: &str) -> String {
    error.split(" (").next().unwrap_or(error).trim_end_matches('.').to_owned()
}

/// Repair: keep a copy of the damaged file, write clean settings. Restore: put that copy back.
pub fn repair_settings(dir: &Path) -> Result<String> {
    let file = dir.join("settings.json");
    if let Ok(bytes) = std::fs::read(&file)
        && serde_json::from_slice::<settings::Settings>(&bytes).is_err()
    {
        crate::system::write_atomic(&dir.join(format!("settings.json{}", collections::BROKEN)), &bytes)?;
    }
    settings::save(dir, settings::current())?;
    Ok("Settings repaired. A copy of the damaged file is kept next to it.".into())
}

pub fn restore_settings(dir: &Path) -> Result<String> {
    let copy = dir.join(format!("settings.json{}", collections::BROKEN));
    let bytes = std::fs::read(&copy).map_err(|_| "There is no saved copy to restore.".to_owned())?;
    crate::system::write_atomic(&dir.join("settings.json"), &bytes)?;
    std::fs::remove_file(&copy)?;
    settings::load(dir);
    Ok("The old settings file is back. If it is still damaged, Fit uses its defaults again.".into())
}

pub fn clear_store_cache(dir: &Path) -> Result<String> {
    let file = dir.join("meta.json");
    if file.exists() {
        std::fs::remove_file(&file)?;
    }
    Ok("Cleared the cached store details. Fit downloads them again when needed.".into())
}
