use crate::Text;
use crate::Result;
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::RwLock};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub games_folder: String,
    pub scan_on_start: bool,
    pub rescan_on_change: bool,
    pub restart_idle_steam: bool,
    pub uninstall_permanent: bool,
    pub window_timeout: u64,
    pub settle_seconds: u64,
    pub close_grace: u64,
    pub collection_order: String,
    pub sort: String,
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
    /// How Fit signs in to the Deck: agent, password or key.
    pub deck_auth: String,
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
    pub extra_game_folders: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            games_folder: r"D:\Games".into(),
            scan_on_start: true,
            rescan_on_change: true,
            restart_idle_steam: true,
            uninstall_permanent: false,
            window_timeout: 90,
            settle_seconds: 5,
            close_grace: 8,
            collection_order: "local-first".into(),
            sort: "name".into(),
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
            deck_auth: "agent".into(),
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
            extra_game_folders: Vec::new(),
        }
    }
}

impl Settings {
    pub fn sanitized(mut self) -> Self {
        let fallback = Self::default();
        self.games_folder = self.games_folder.trim().to_owned();
        if self.games_folder.is_empty() { self.games_folder = fallback.games_folder; }
        self.window_timeout = self.window_timeout.clamp(30, 600);
        self.settle_seconds = self.settle_seconds.clamp(2, 30);
        self.close_grace = self.close_grace.clamp(3, 60);
        if !matches!(self.collection_order.as_str(), "local-first" | "steam-first") { self.collection_order = fallback.collection_order; }
        if !matches!(self.sort.as_str(), "name" | "name-desc" | "status") { self.sort = fallback.sort; }
        self.cover_size = self.cover_size.clamp(100, 260);
        self.max_cover_kb = self.max_cover_kb.clamp(256, 4096);
        self.history_length = self.history_length.clamp(20, 2000);
        let host_like = |value: &str| value.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c));
        self.deck_host = self.deck_host.trim().to_owned();
        if !host_like(&self.deck_host) { self.deck_host = fallback.deck_host.clone(); }
        self.deck_user = self.deck_user.trim().to_owned();
        if self.deck_user.is_empty() || !host_like(&self.deck_user) { self.deck_user = fallback.deck_user.clone(); }
        if !matches!(self.deck_auth.as_str(), "agent" | "password" | "key") { self.deck_auth = fallback.deck_auth.clone(); }
        self.deck_moonlight_host = self.deck_moonlight_host.trim().chars().filter(|c| !c.is_control() && *c != '"').collect();
        for (value, default) in [(&mut self.deck_steam_collection, &fallback.deck_steam_collection), (&mut self.deck_local_collection, &fallback.deck_local_collection)] {
            *value = value.trim().chars().filter(|c| !c.is_control()).take(60).collect();
            if value.is_empty() { *value = default.clone(); }
        }
        if !["", "1280x800", "1280x720", "1920x1080", "2560x1440", "3840x2160"].contains(&self.deck_resolution.as_str()) { self.deck_resolution.clear(); }
        if !["", "30", "40", "60", "90", "120"].contains(&self.deck_fps.as_str()) { self.deck_fps.clear(); }
        if !self.deck_bitrate.bytes().all(|c| c.is_ascii_digit()) || self.deck_bitrate.parse::<u32>().is_ok_and(|rate| !(500..=150_000).contains(&rate)) { self.deck_bitrate.clear(); }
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

pub fn load(dir: &Path) -> Settings {
    let settings = fs::read(dir.join("settings.json")).ok()
        .and_then(|bytes| serde_json::from_slice::<Settings>(&bytes).ok())
        .unwrap_or_default().sanitized();
    if let Ok(mut value) = CURRENT.write() { *value = Some(settings.clone()); }
    settings
}

pub fn save(dir: &Path, settings: Settings) -> Result<Settings> {
    let settings = settings.sanitized();
    let file = dir.join("settings.json");
    crate::system::write_bytes(&file, serde_json::to_vec_pretty(&settings).text()?).text()?;
    if let Ok(mut value) = CURRENT.write() { *value = Some(settings.clone()); }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_are_clamped_and_unknown_choices_reset() {
        let settings = Settings { games_folder: "  ".into(), window_timeout: 5, cover_size: 999, sort: "random".into(), collection_order: "x".into(), max_cover_kb: 1, history_length: 0, ..Settings::default() }.sanitized();
        assert_eq!(settings.games_folder, r"D:\Games");
        assert_eq!((settings.window_timeout, settings.cover_size, settings.max_cover_kb, settings.history_length), (30, 260, 256, 20));
        assert_eq!((settings.sort.as_str(), settings.collection_order.as_str()), ("name", "local-first"));
    }

    #[test]
    fn settings_round_trip_and_tolerate_missing_fields() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(load(dir.path()), Settings::default());
        fs::write(dir.path().join("settings.json"), r#"{"gamesFolder":"E:\\Games","showBadges":false}"#).unwrap();
        let loaded = load(dir.path());
        assert_eq!((loaded.games_folder.as_str(), loaded.show_badges, loaded.restart_idle_steam), (r"E:\Games", false, true));
        let saved = save(dir.path(), Settings { sort: "status".into(), ..loaded }).unwrap();
        assert_eq!(load(dir.path()), saved);
        assert_eq!(current().sort, "status");
    }
}
