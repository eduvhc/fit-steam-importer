use crate::Result;
use crate::Text;
use serde::{Deserialize, Serialize};
use std::{path::Path, sync::RwLock};

/// The settings file format. Bump it and add a step to `migrate` when a field changes meaning.
pub const VERSION: u32 = 1;

/// Defines a settings choice: an enum stored as a kebab-case string. An unknown value read from
/// the file falls back to the default instead of failing the whole file.
macro_rules! choice {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $text:literal),+ $(,)? } default $default:ident) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
        pub enum $name { $($(#[$variant_meta])* #[serde(rename = $text)] $variant,)+ }
        impl $name {
            pub fn as_str(self) -> &'static str { match self { $(Self::$variant => $text,)+ } }
        }
        impl PartialEq<&str> for $name { fn eq(&self, other: &&str) -> bool { self.as_str() == *other } }
    };
}

choice! {
    /// How Fit signs in to the Deck.
    DeckAuth { #[default] Agent = "agent", Password = "password", Key = "key" } default Agent
}
choice! {
    /// How a game sent to the Deck shows there: one tile that plays the copy when it is complete and
    /// streams otherwise, or a tile for the copy next to the streaming one.
    DeckCopyTile { #[default] Shared = "one", Separate = "separate" } default Shared
}
choice! {
    /// The library order.
    Sort { #[default] Name = "name", NameDesc = "name-desc", Status = "status" } default Name
}
choice! {
    /// Which collections come first in the sidebar.
    CollectionOrder { #[default] LocalFirst = "local-first", SteamFirst = "steam-first" } default LocalFirst
}

/// Reads a choice, keeping the default when the stored value is unknown.
fn lenient<'de, D: serde::Deserializer<'de>, T: Default + serde::de::DeserializeOwned>(deserializer: D) -> std::result::Result<T, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(value).unwrap_or_default())
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// The file format version (see `VERSION` and `migrate`).
    pub version: u32,
    pub games_folder: String,
    pub scan_on_start: bool,
    pub rescan_on_change: bool,
    pub restart_idle_steam: bool,
    pub uninstall_permanent: bool,
    pub window_timeout: u64,
    pub settle_seconds: u64,
    pub close_grace: u64,
    #[serde(deserialize_with = "lenient")]
    #[specta(type = CollectionOrder)]
    pub collection_order: CollectionOrder,
    #[serde(deserialize_with = "lenient")]
    #[specta(type = Sort)]
    pub sort: Sort,
    pub cover_size: u32,
    pub show_badges: bool,
    pub local_cache_first: bool,
    pub max_cover_kb: u32,
    pub history_length: u32,
    pub artwork_to_vibepollo: bool,
    pub sgdb_in_fallback: bool,
    pub sgdb_styles: String,
    pub sgdb_nsfw: bool,
    pub sgdb_humor: bool,
    pub sgdb_epilepsy: bool,
    pub sgdb_static_only: bool,
    pub deck_enabled: bool,
    pub deck_host: String,
    pub deck_user: String,
    #[serde(deserialize_with = "lenient")]
    #[specta(type = DeckAuth)]
    pub deck_auth: DeckAuth,
    pub deck_moonlight_host: String,
    pub deck_steam_collection: String,
    pub deck_local_collection: String,
    pub deck_resolution: String,
    pub deck_fps: String,
    pub deck_bitrate: String,
    pub deck_excluded: Vec<String>,
    pub deck_excluded_games: Vec<String>,
    pub deck_included: Vec<String>,
    pub deck_kind_collections: bool,
    pub deck_auto_sync: bool,
    #[serde(deserialize_with = "lenient")]
    #[specta(type = DeckCopyTile)]
    pub deck_copy_tile: DeckCopyTile,
    /// The SSH Toggle tip on the Deck page was closed; it stays closed.
    pub ssh_tip_dismissed: bool,
    pub extra_game_folders: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            version: VERSION,
            games_folder: crate::platform::games(),
            scan_on_start: true,
            rescan_on_change: true,
            restart_idle_steam: true,
            uninstall_permanent: false,
            window_timeout: 90,
            settle_seconds: 5,
            close_grace: 8,
            collection_order: CollectionOrder::LocalFirst,
            sort: Sort::Name,
            cover_size: 150,
            show_badges: true,
            local_cache_first: true,
            max_cover_kb: 1024,
            history_length: 200,
            artwork_to_vibepollo: true,
            sgdb_in_fallback: true,
            sgdb_styles: String::new(),
            sgdb_nsfw: false,
            sgdb_humor: false,
            sgdb_epilepsy: false,
            sgdb_static_only: true,
            deck_enabled: true,
            deck_host: "steamdeck.local".into(),
            deck_user: "deck".into(),
            deck_auth: DeckAuth::Agent,
            deck_moonlight_host: String::new(),
            deck_steam_collection: "PC · Steam".into(),
            deck_local_collection: "PC · Non-Steam".into(),
            deck_resolution: String::new(),
            deck_fps: String::new(),
            deck_bitrate: String::new(),
            deck_excluded: ["Desktop", "Steam Big Picture", "Remote Input", "Remote Monitor"].map(String::from).to_vec(),
            deck_excluded_games: Vec::new(),
            deck_included: Vec::new(),
            deck_kind_collections: true,
            deck_auto_sync: true,
            deck_copy_tile: DeckCopyTile::Shared,
            ssh_tip_dismissed: false,
            extra_game_folders: Vec::new(),
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        let fallback = Self::default();
        self.games_folder = self.games_folder.trim().to_owned();
        if self.games_folder.is_empty() {
            self.games_folder = fallback.games_folder;
        }
        self.window_timeout = self.window_timeout.clamp(30, 600);
        self.settle_seconds = self.settle_seconds.clamp(2, 30);
        self.close_grace = self.close_grace.clamp(3, 60);
        self.version = VERSION;
        self.cover_size = self.cover_size.clamp(100, 260);
        self.max_cover_kb = self.max_cover_kb.clamp(256, 4096);
        self.history_length = self.history_length.clamp(20, 2000);
        let host_like = |value: &str| value.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c));
        self.deck_host = self.deck_host.trim().to_owned();
        if !host_like(&self.deck_host) {
            self.deck_host = fallback.deck_host.clone();
        }
        self.deck_user = self.deck_user.trim().to_owned();
        if self.deck_user.is_empty() || !host_like(&self.deck_user) {
            self.deck_user = fallback.deck_user.clone();
        }
        self.deck_moonlight_host = self.deck_moonlight_host.trim().chars().filter(|c| !c.is_control() && *c != '"').collect();
        for (value, default) in [(&mut self.deck_steam_collection, &fallback.deck_steam_collection), (&mut self.deck_local_collection, &fallback.deck_local_collection)] {
            *value = value.trim().chars().filter(|c| !c.is_control()).take(60).collect();
            if value.is_empty() {
                *value = default.clone();
            }
        }
        if !["", "1280x800", "1280x720", "1920x1080", "2560x1440", "3840x2160"].contains(&self.deck_resolution.as_str()) {
            self.deck_resolution.clear();
        }
        if !["", "30", "40", "60", "90", "120"].contains(&self.deck_fps.as_str()) {
            self.deck_fps.clear();
        }
        if !self.deck_bitrate.bytes().all(|c| c.is_ascii_digit()) || self.deck_bitrate.parse::<u32>().is_ok_and(|rate| !(500..=150_000).contains(&rate)) {
            self.deck_bitrate.clear();
        }
        for list in [&mut self.deck_excluded, &mut self.deck_excluded_games, &mut self.deck_included] {
            let mut seen = std::collections::BTreeSet::new();
            list.retain(|item| !item.trim().is_empty() && item.len() <= 400 && seen.insert(item.trim().to_lowercase()));
        }
        self.sgdb_styles = self.sgdb_styles.split(',').map(str::trim).filter(|style| crate::sgdb::STYLES.contains(style)).collect::<Vec<_>>().join(",");
        self
    }
}

static CURRENT: RwLock<Option<Settings>> = RwLock::new(None);

pub fn current() -> Settings {
    CURRENT.read().ok().and_then(|value| value.clone()).unwrap_or_default()
}

/// Brings a settings file written by an older version up to `VERSION`, one step at a time.
/// Files without a `version` are version 0 (every release before the field existed).
pub fn migrate(mut value: serde_json::Value) -> serde_json::Value {
    let Some(object) = value.as_object_mut() else { return value };
    let mut version = object.get("version").and_then(serde_json::Value::as_u64).unwrap_or(0);
    while version < u64::from(VERSION) {
        match version {
            // 0 → 1: the version field itself; the fields kept their names and meaning.
            0 => {}
            _ => unreachable!("no settings migration from version {version}"),
        }
        version += 1;
    }
    object.insert("version".into(), version.into());
    value
}

pub fn load(dir: &Path) -> Settings {
    let raw = crate::collections::load::<serde_json::Value>(&dir.join("settings.json"));
    let settings = if raw.is_null() { Settings::default() } else { serde_json::from_value(migrate(raw)).unwrap_or_default() }.sanitized();
    if let Ok(mut value) = CURRENT.write() {
        *value = Some(settings.clone());
    }
    settings
}

pub fn save(dir: &Path, settings: Settings) -> Result<Settings> {
    let settings = settings.sanitized();
    let file = dir.join("settings.json");
    crate::system::write_bytes(&file, serde_json::to_vec_pretty(&settings).text()?).text()?;
    if let Ok(mut value) = CURRENT.write() {
        *value = Some(settings.clone());
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_clamped_and_unknown_choices_reset() {
        let settings = Settings { games_folder: "  ".into(), window_timeout: 5, cover_size: 999, max_cover_kb: 1, history_length: 0, ..Settings::default() }.sanitized();
        assert_eq!(settings.games_folder, crate::platform::games());
        assert_eq!((settings.window_timeout, settings.cover_size, settings.max_cover_kb, settings.history_length), (30, 260, 256, 20));
    }

    #[test]
    fn unknown_choices_fall_back_to_their_defaults() {
        let settings: Settings = serde_json::from_str(r#"{"sort":"random","collectionOrder":"x","deckAuth":7,"showBadges":false}"#).unwrap();
        assert_eq!((settings.sort, settings.collection_order, settings.deck_auth, settings.show_badges), (Sort::Name, CollectionOrder::LocalFirst, DeckAuth::Agent, false));
        let json = serde_json::to_value(Settings { sort: Sort::NameDesc, deck_auth: DeckAuth::Key, ..Settings::default() }).unwrap();
        assert_eq!((json["sort"].as_str(), json["deckAuth"].as_str(), json["collectionOrder"].as_str()), (Some("name-desc"), Some("key"), Some("local-first")));
    }

    #[test]
    fn a_version_0_file_loads_and_is_saved_as_the_current_version() {
        let dir = tempfile::tempdir().unwrap();
        let v0 = r#"{"gamesFolder":"E:\\Games","sort":"status","collectionOrder":"steam-first","deckAuth":"password","coverSize":180,"deckExcluded":["Desktop"]}"#;
        std::fs::write(dir.path().join("settings.json"), v0).unwrap();
        let loaded = load(dir.path());
        assert_eq!(loaded.version, VERSION);
        assert_eq!(
            (loaded.games_folder.as_str(), loaded.sort, loaded.collection_order, loaded.deck_auth, loaded.cover_size),
            (r"E:\Games", Sort::Status, CollectionOrder::SteamFirst, DeckAuth::Password, 180)
        );
        save(dir.path(), loaded.clone()).unwrap();
        let written: serde_json::Value = serde_json::from_slice(&std::fs::read(dir.path().join("settings.json")).unwrap()).unwrap();
        assert_eq!(written["version"], VERSION);
        assert_eq!(migrate(written.clone()), written, "a current file needs no migration");
    }

    #[test]
    fn settings_round_trip_and_tolerate_missing_fields() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Settings::default());
        std::fs::write(dir.path().join("settings.json"), r#"{"gamesFolder":"E:\\Games","showBadges":false}"#).unwrap();
        let loaded = load(dir.path());
        assert_eq!((loaded.games_folder.as_str(), loaded.show_badges, loaded.restart_idle_steam), (r"E:\Games", false, true));
        let saved = save(dir.path(), Settings { sort: Sort::Status, ..loaded }).unwrap();
        assert_eq!(load(dir.path()), saved);
        assert_eq!(current().sort, Sort::Status);
    }
}
