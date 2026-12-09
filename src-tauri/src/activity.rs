use crate::Text;
use crate::{Game, Shared, now};
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize, specta::Type)]
pub struct Activity {
    pub time: u64,
    pub kind: String,
    pub game: Option<String>,
    pub name: Option<String>,
    pub message: String,
    pub detail: String,
    #[serde(default)]
    pub area: String,
}

pub fn area_of(entry: &Activity) -> &'static str {
    let message = entry.message.to_lowercase();
    if entry.game.is_some() {
        "game"
    } else if entry.kind == "deck" || message.contains("steam deck") {
        "deck"
    } else if entry.kind == "collections" || message.contains("collection") {
        "collections"
    } else if message.contains("vibepollo") {
        "vibepollo"
    } else if entry.kind == "cover" || message.contains("cover") {
        "covers"
    } else if message.contains("steam") {
        "steam"
    } else {
        "system"
    }
}

fn with_area(mut entry: Activity) -> Activity {
    if entry.area.is_empty() {
        entry.area = area_of(&entry).into();
    }
    entry
}

fn append_debug(file: Option<&Path>, line: &str) {
    let Some(file) = file else { return };
    if let Ok(mut output) = fs::OpenOptions::new().create(true).append(true).open(file) {
        let _ = writeln!(output, "[{}] {}", now(), line.replace('\n', " | "));
    }
}

pub fn log(state: &Shared, line: impl Into<String>) {
    let line = line.into();
    tracing::info!("{line}");
    let file = state.lock().ok().and_then(|state| state.data_dir.clone()).map(|dir| dir.join("debug.log"));
    append_debug(file.as_deref(), &line);
}

pub fn belongs(entry: &Activity) -> bool {
    entry.game.is_some() || entry.kind != "info"
}

pub fn event(state: &Shared, kind: &str, game: Option<&Game>, message: impl Into<String>, detail: impl Into<String>) {
    let entry = with_area(Activity {
        time: now(),
        kind: kind.into(),
        game: game.map(Game::key),
        name: game.map(|game| game.name.clone()),
        message: message.into(),
        detail: detail.into(),
        area: String::new(),
    });
    let Ok(mut running) = state.lock() else { return };
    let dir = running.data_dir.clone();
    append_debug(dir.as_ref().map(|dir| dir.join("debug.log")).as_deref(), &format!("{} · {} {}", entry.kind, entry.message, entry.detail));
    if !belongs(&entry) {
        return;
    }
    push(&mut running.view.log, entry);
    if let Some(dir) = dir {
        let _ = save(&dir.join("activity.json"), &running.view.log);
    }
}

pub fn push(entries: &mut Vec<Activity>, entry: Activity) {
    entries.push(entry);
    let keep = (crate::settings::current().history_length as usize).max(1);
    if entries.len() > keep {
        entries.drain(..entries.len() - keep);
    }
}

pub fn load(file: &Path) -> Vec<Activity> {
    let entries: Vec<Activity> = fs::read(file).ok().and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    entries.into_iter().filter(belongs).map(with_area).collect()
}

pub fn save(file: &Path, entries: &[Activity]) -> crate::Result<()> {
    if let Some(parent) = file.parent() {
        fs::create_dir_all(parent).text()?;
    }
    crate::system::write_bytes(file, serde_json::to_vec(entries).text()?).text()
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEEP: usize = 200;

    fn entry(message: &str) -> Activity {
        Activity { time: 1, kind: "info".into(), game: None, name: None, message: message.into(), detail: String::new(), area: String::new() }
    }

    #[test]
    fn old_entries_get_an_area_when_loaded() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("activity.json");
        let old = r#"[
            {"time":1,"kind":"steam-added","game":"app:1","name":"Portal","message":"Added to Steam","detail":""},
            {"time":2,"kind":"deck","game":null,"name":null,"message":"Synced to Steam Deck","detail":"2 added"},
            {"time":3,"kind":"error","game":null,"name":null,"message":"Steam Deck was not changed","detail":"x"},
            {"time":4,"kind":"collections","game":null,"name":null,"message":"Collections synced to Steam","detail":""},
            {"time":5,"kind":"error","game":null,"name":null,"message":"Could not read Vibepollo apps","detail":""},
            {"time":6,"kind":"warning","game":null,"name":null,"message":"Cover reverted by Vibepollo","detail":""},
            {"time":7,"kind":"cover","game":null,"name":null,"message":"Cover fixed","detail":""},
            {"time":8,"kind":"error","game":null,"name":null,"message":"Steam was not changed","detail":""},
            {"time":9,"kind":"error","game":null,"name":null,"message":"Scan stopped","detail":""}
        ]"#;
        std::fs::write(&file, old).unwrap();
        let areas: Vec<String> = load(&file).into_iter().map(|entry| entry.area).collect();
        assert_eq!(areas, ["game", "deck", "deck", "collections", "vibepollo", "vibepollo", "covers", "steam", "system"]);
        let kept = Activity { area: "steam".into(), ..entry("Collections synced") };
        assert_eq!(with_area(kept).area, "steam");
        save(&file, &load(&file)).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains(r#""area":"deck""#));
    }

    #[test]
    fn activity_keeps_the_newest_entries_and_round_trips() {
        let mut entries = Vec::new();
        for index in 0..KEEP + 5 {
            push(&mut entries, Activity { kind: "warning".into(), area: "system".into(), ..entry(&index.to_string()) });
        }
        assert_eq!(entries.len(), KEEP);
        assert_eq!(entries[0].message, "5");
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("activity.json");
        save(&file, &entries).unwrap();
        assert_eq!(load(&file), entries);
        assert!(load(&folder.path().join("missing.json")).is_empty());
    }

    #[test]
    fn account_events_stay_out_of_activity() {
        assert!(!belongs(&entry("Signed in to Vibepollo")));
        assert!(belongs(&Activity { game: Some("app:1".into()), ..entry("Added to Steam") }));
        assert!(belongs(&Activity { kind: "error".into(), ..entry("Scan stopped") }));
    }
}
