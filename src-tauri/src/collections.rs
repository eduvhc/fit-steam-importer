use crate::Result;
use crate::Text;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct Meta {
    pub kind: String,
    pub genres: Vec<String>,
    pub categories: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct MetaCache {
    pub apps: BTreeMap<u32, Meta>,
    pub names: BTreeMap<String, u32>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct Chip {
    pub field: String,
    pub value: String,
    pub negate: bool,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct Rule {
    pub mode: String,
    pub chips: Vec<Chip>,
}

impl Rule {
    fn is_empty(&self) -> bool {
        self.chips.is_empty() && self.mode.is_empty()
    }
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct Collection {
    pub id: String,
    pub name: String,
    pub games: Vec<String>,
    pub sync_pc: bool,
    pub sync_deck: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dynamic: bool,
    #[serde(skip_serializing_if = "Rule::is_empty")]
    pub rule: Rule,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct Store {
    pub collections: Vec<Collection>,
    pub synced_pc: Vec<String>,
    pub synced_deck: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Facts {
    pub key: String,
    pub steam: bool,
    pub vibepollo: bool,
    pub deck: bool,
    pub kind: String,
    pub tags: BTreeSet<String>,
}

const GROUPS: &[(&str, &[&str])] = &[
    ("FPS", &["fps", "first-person shooter"]),
    ("Shooter", &["shooter", "fps", "first-person shooter", "third-person shooter", "third person shooter", "looter shooter", "hero shooter", "arena shooter", "tactical shooter"]),
    ("Tactical", &["tactical", "tactical shooter", "military", "realistic", "war", "milsim", "mil-sim", "swat"]),
    ("Open World", &["open world", "sandbox"]),
    ("Crime", &["crime", "mafia", "heist"]),
    ("Action-Adventure", &["action-adventure", "action adventure", "hack and slash", "souls-like", "stealth", "third person", "third-person"]),
    ("Action", &["action"]),
    ("Adventure", &["adventure"]),
    ("Roguelike", &["roguelike", "roguelite", "rogue-like", "rogue-lite", "action roguelike"]),
    ("Racing", &["racing", "rally", "racing sim"]),
    ("Simulation", &["simulation", "flight", "drone"]),
    ("RPG", &["rpg", "action rpg", "jrpg"]),
    ("Strategy", &["strategy", "rts", "turn-based strategy"]),
    ("Story Rich", &["story rich", "narrative", "cinematic"]),
    ("Co-op", &["co-op", "online co-op", "lan co-op", "shared/split screen co-op", "online co-op ", "cooperative"]),
    ("Multiplayer", &["multi-player", "multiplayer", "online pvp", "pvp", "massively multiplayer", "mmo", "cross-platform multiplayer"]),
    ("Single-player", &["single-player", "singleplayer"]),
];

const SOFTWARE: &[&str] = &[
    "utilities",
    "software",
    "video production",
    "audio production",
    "design & illustration",
    "animation & modeling",
    "photo editing",
    "web publishing",
    "game development",
    "software training",
    "education",
    "accounting",
];

pub fn kind_of(meta: &Meta) -> String {
    let software = !meta.genres.is_empty() && meta.genres.iter().all(|genre| SOFTWARE.contains(&genre.trim().to_lowercase().as_str()));
    if meta.kind == "game" && software { "application".into() } else { meta.kind.clone() }
}

pub fn search_terms(name: &str) -> Vec<String> {
    let clean: String = name.chars().map(|c| if matches!(c, '\u{2013}' | '\u{2014}' | '\u{2122}' | '\u{00ae}') { ' ' } else { c }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut terms = vec![name.to_owned(), clean.clone()];
    for cut in [" - ", ":"] {
        if let Some((head, _)) = clean.split_once(cut) {
            terms.push(head.trim().to_owned());
        }
    }
    terms.dedup();
    terms
}

pub fn normalize(meta: &Meta) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for raw in meta.genres.iter().chain(&meta.categories).chain(&meta.tags) {
        let word = raw.trim().to_lowercase();
        for (name, aliases) in GROUPS {
            if aliases.contains(&word.as_str()) {
                found.insert((*name).to_owned());
            }
        }
    }
    if found.contains("Action") && found.contains("Adventure") {
        found.insert("Action-Adventure".into());
    }
    found
}

fn chip_matches(chip: &Chip, facts: &Facts) -> bool {
    let value = chip.value.as_str();
    let hit = match chip.field.as_str() {
        "tag" => facts.tags.contains(value),
        "kind" => (value == "steam") == facts.steam,
        "vibepollo" => facts.vibepollo == (value != "no"),
        "deck" => facts.deck == (value != "no"),
        _ => false,
    };
    hit != chip.negate
}

fn matches(rule: &Rule, facts: &Facts) -> bool {
    if rule.chips.is_empty() {
        return false;
    }
    if rule.mode == "any" { rule.chips.iter().any(|chip| chip_matches(chip, facts)) } else { rule.chips.iter().all(|chip| chip_matches(chip, facts)) }
}

pub fn members(collection: &Collection, facts: &[Facts]) -> Vec<String> {
    collection.games.iter().filter(|key| facts.iter().any(|item| &item.key == *key)).cloned().collect()
}

pub fn migrate_dynamic(store: &mut Store, facts: &[Facts]) -> bool {
    let tagged = facts.iter().any(|item| !item.tags.is_empty());
    let mut changed = false;
    for collection in store.collections.iter_mut().filter(|collection| collection.dynamic) {
        collection.rule.chips.retain(|chip| matches!(chip.field.as_str(), "tag" | "kind" | "vibepollo" | "deck") && !chip.value.is_empty());
        if facts.is_empty() || (!tagged && collection.rule.chips.iter().any(|chip| chip.field == "tag")) {
            continue;
        }
        collection.games = facts.iter().filter(|item| item.kind == "game" && matches(&collection.rule, item)).map(|item| item.key.clone()).collect();
        collection.dynamic = false;
        collection.rule = Rule::default();
        changed = true;
    }
    changed
}

pub fn slug(name: &str) -> String {
    let base: String = name.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let base = base.split('-').filter(|part| !part.is_empty()).collect::<Vec<_>>().join("-");
    format!("fit-c-{}-{:08x}", if base.is_empty() { "collection" } else { &base }, crc32fast::hash(name.as_bytes()))
}

pub fn sanitize(mut store: Store) -> Store {
    let mut seen = BTreeSet::new();
    store.collections.retain_mut(|collection| {
        collection.name = collection.name.trim().chars().filter(|c| !c.is_control()).take(60).collect();
        if collection.name.is_empty() {
            return false;
        }
        if collection.id.is_empty() || !collection.id.starts_with("fit-c-") {
            collection.id = slug(&collection.name);
        }
        let mut keys = BTreeSet::new();
        collection.games.retain(|key| keys.insert(key.clone()));
        seen.insert(collection.id.clone())
    });
    store
}

/// Suffix of the copy Fit keeps when it finds a damaged file, before it starts over with an empty one.
pub const BROKEN: &str = ".broken";

/// Reads a JSON file. A damaged file is copied to `<name>.broken` first, so starting over never loses it.
pub fn load<T: Default + for<'a> Deserialize<'a>>(file: &Path) -> T {
    let Ok(bytes) = fs::read(file) else { return T::default() };
    if let Ok(value) = serde_json::from_slice(&bytes) {
        value
    } else {
        keep_broken(file, &bytes);
        T::default()
    }
}

pub fn keep_broken(file: &Path, bytes: &[u8]) {
    let mut name = file.as_os_str().to_owned();
    name.push(BROKEN);
    let copy = std::path::PathBuf::from(name);
    if fs::read(&copy).ok().as_deref() != Some(bytes) {
        let _ = crate::system::write_atomic(&copy, bytes);
    }
}

pub fn save<T: Serialize>(file: &Path, value: &T) -> Result<()> {
    crate::system::write_bytes(file, serde_json::to_vec_pretty(value).text()?).text()
}

pub fn excluded(title: &str, steam_kind: Option<&str>, game_key: Option<&str>, settings: &crate::settings::Settings) -> Option<&'static str> {
    if settings.deck_excluded.iter().any(|name| name.eq_ignore_ascii_case(title.trim())) {
        return Some("Excluded app");
    }
    if game_key.is_some_and(|key| settings.deck_excluded_games.iter().any(|item| item == key)) {
        return Some("Excluded game");
    }
    if steam_kind.is_some_and(|kind| !kind.is_empty() && kind != "game") && !settings.deck_included.iter().any(|name| name.eq_ignore_ascii_case(title.trim())) {
        return Some("Not a game on Steam");
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn driving_alone_is_not_racing() {
        let vice_city = Meta { kind: "game".into(), genres: vec!["Action".into()], tags: vec!["Open World".into(), "Driving".into(), "Crime".into()], ..Meta::default() };
        assert!(!normalize(&vice_city).contains("Racing"));
        let dirt = Meta { kind: "game".into(), genres: vec!["Racing".into()], tags: vec!["Driving".into()], ..Meta::default() };
        assert!(normalize(&dirt).contains("Racing"));
    }

    #[test]
    fn software_and_search_terms() {
        let obs = Meta { kind: "game".into(), genres: vec!["Utilities".into(), "Video Production".into()], ..Meta::default() };
        assert_eq!(kind_of(&obs), "application");
        assert_eq!(kind_of(&Meta { kind: "game".into(), genres: vec!["Action".into()], ..Meta::default() }), "game");
        let terms = search_terms("Grand Theft Auto III \u{2013} The Definitive Edition");
        assert!(terms.contains(&"Grand Theft Auto III The Definitive Edition".to_owned()));
    }

    fn facts(key: &str, steam: bool, tags: &[&str]) -> Facts {
        Facts { key: key.into(), steam, vibepollo: true, deck: false, kind: "game".into(), tags: tags.iter().map(|tag| (*tag).to_owned()).collect() }
    }

    fn meta(genres: &[&str], categories: &[&str], tags: &[&str]) -> Meta {
        let list = |items: &[&str]| items.iter().map(|item| (*item).to_owned()).collect();
        Meta { kind: "game".into(), genres: list(genres), categories: list(categories), tags: list(tags) }
    }

    #[test]
    fn genres_and_tags_are_normalized() {
        let tags = normalize(&meta(&["Action", "Adventure"], &["Single-player", "Online Co-op"], &["FPS", "Military", "Open World", "Roguelite"]));
        for expected in ["Action", "Adventure", "Action-Adventure", "Single-player", "Co-op", "Shooter", "Tactical", "Open World", "Roguelike"] {
            assert!(tags.contains(expected), "{expected}");
        }
        assert!(normalize(&meta(&["Racing"], &[], &["Driving"])).contains("Racing"));
        assert!(normalize(&meta(&["Indie"], &[], &[])).is_empty());
    }

    #[test]
    fn dynamic_collections_turn_into_manual_ones_once() {
        let arma = facts("app:1", true, &["Shooter", "Tactical"]);
        let halo = Facts { deck: true, ..facts("app:2", true, &["Shooter"]) };
        let hades = Facts { vibepollo: false, ..facts("C:/Hades.exe", false, &["Roguelike", "Action"]) };
        let tool = Facts { kind: "application".into(), ..facts("app:3", true, &["Shooter", "Tactical"]) };
        let all = vec![arma, halo, hades, tool];
        let old = br#"{"collections":[
            {"id":"fit-c-tactical-1","name":"Tactical & Mil-sim","dynamic":true,"games":[],"rule":{"mode":"all","chips":[{"field":"tag","value":"Tactical"}]},"syncDeck":true},
            {"id":"fit-c-mix-2","name":"Mix","dynamic":true,"rule":{"mode":"any","chips":[{"field":"tag","value":"Roguelike"},{"field":"deck","value":"yes"}]}},
            {"id":"fit-c-shoot-3","name":"Shooters not tactical","dynamic":true,"rule":{"mode":"all","chips":[{"field":"tag","value":"Shooter"},{"field":"tag","value":"Tactical","negate":true}]}},
            {"id":"fit-c-fav-4","name":"Favourites","games":["app:2","gone"]}
        ],"syncedDeck":["fit-c-tactical-1"]}"#;
        let mut store: Store = serde_json::from_slice(old).unwrap();
        let pending = String::from_utf8(serde_json::to_vec(&store).unwrap()).unwrap();
        assert!(pending.contains("\"dynamic\":true") && pending.contains("Tactical"), "{pending}");
        assert!(migrate_dynamic(&mut store, &all));
        let games = |index: usize| store.collections[index].games.clone();
        assert_eq!(games(0), vec!["app:1".to_owned()]);
        assert_eq!(games(1), vec!["app:2".to_owned(), "C:/Hades.exe".to_owned()]);
        assert_eq!(games(2), vec!["app:2".to_owned()]);
        assert_eq!(games(3), vec!["app:2".to_owned(), "gone".to_owned()]);
        assert!(store.collections[0].sync_deck && store.collections.iter().all(|collection| !collection.dynamic));
        assert_eq!(members(&store.collections[3], &all), vec!["app:2".to_owned()]);
        let saved = String::from_utf8(serde_json::to_vec(&store).unwrap()).unwrap();
        assert!(!saved.contains("dynamic") && !saved.contains("rule"), "{saved}");
        assert!(!migrate_dynamic(&mut store, &all));
        let again: Store = serde_json::from_str(&saved).unwrap();
        assert_eq!(again.collections[0].games, vec!["app:1".to_owned()]);
    }

    #[test]
    fn stores_are_sanitized() {
        let store = sanitize(Store {
            collections: vec![
                Collection { name: "  Shooters ".into(), games: vec!["a".into(), "a".into()], ..Collection::default() },
                Collection { name: "Shooters".into(), ..Collection::default() },
                Collection { name: " ".into(), ..Collection::default() },
            ],
            ..Store::default()
        });
        assert_eq!(store.collections.len(), 1);
        let first = &store.collections[0];
        assert_eq!((first.name.as_str(), first.games.len()), ("Shooters", 1));
        assert!(first.id.starts_with("fit-c-shooters-"));
    }

    #[test]
    fn deck_exclusions_cover_utilities_games_and_non_games() {
        let settings = crate::settings::Settings { deck_excluded_games: vec!["app:9".into()], deck_included: vec!["OBS Studio".into()], ..crate::settings::Settings::default() };
        assert_eq!(excluded("Desktop", None, None, &settings), Some("Excluded app"));
        assert_eq!(excluded("Remote Monitor", None, None, &settings), Some("Excluded app"));
        assert_eq!(excluded("Hades", None, Some("app:9"), &settings), Some("Excluded game"));
        assert_eq!(excluded("Wallpaper Engine", Some("application"), None, &settings), Some("Not a game on Steam"));
        assert_eq!(excluded("OBS Studio", Some("application"), None, &settings), None);
        assert_eq!(excluded("Hades", Some("game"), Some("app:1"), &settings), None);
    }
}
