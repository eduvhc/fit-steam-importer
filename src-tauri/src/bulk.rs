use crate::{Game, vibepollo::ADDED};
use serde::Deserialize;

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Target {
    Steam,
    Vibepollo,
    Both,
}

pub fn steam_applies(game: &Game, add: bool) -> bool {
    game.app_id.is_none() && if add { game.shortcut_id.is_none() && game.store_id.is_some() } else { game.shortcut_id.is_some() }
}

pub fn vibepollo_applies(game: &Game, add: bool) -> bool {
    if add { game.vibepollo.is_none() && (game.app_id.is_some() || !game.target.as_os_str().is_empty()) } else { game.vibepollo == Some(ADDED) }
}

#[derive(Default)]
pub struct Plan {
    pub steam: Vec<Game>,
    pub vibepollo: Vec<Game>,
}

impl Plan {
    pub fn total(&self) -> usize {
        self.steam.len() + self.vibepollo.len()
    }
}

pub fn plan(games: &[Game], keys: &[String], add: bool, target: Target) -> Plan {
    let chosen = games.iter().filter(|game| keys.contains(&game.key()));
    let mut plan = Plan::default();
    for game in chosen {
        if target != Target::Vibepollo && steam_applies(game, add) {
            plan.steam.push(game.clone());
        }
        if target != Target::Steam && vibepollo_applies(game, add) {
            plan.vibepollo.push(game.clone());
        }
    }
    plan
}

pub fn nothing_to_do(add: bool, target: Target) -> String {
    let (verb, preposition) = if add { ("added", "to") } else { ("removed", "from") };
    let place = match target {
        Target::Steam => "Steam",
        Target::Vibepollo => "Vibepollo",
        Target::Both => "Steam or Vibepollo",
    };
    format!("Nothing in this selection can be {verb} {preposition} {place}.")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vibepollo::SYNCED;
    use std::path::PathBuf;

    fn steam(id: u32, vibepollo: Option<&'static str>) -> Game {
        Game { app_id: Some(id), vibepollo, ..Game::review(format!("Steam {id}"), String::new()) }
    }

    fn local(name: &str, shortcut: Option<u32>, store: Option<u32>, vibepollo: Option<&'static str>) -> Game {
        Game { target: PathBuf::from(format!(r"D:\Games\{name}\{name}.exe")), shortcut_id: shortcut, store_id: store, vibepollo, ..Game::review(name.into(), String::new()) }
    }

    #[test]
    fn steam_games_can_never_be_added_to_or_removed_from_steam() {
        for game in [steam(1, None), steam(2, Some(SYNCED)), steam(3, Some(ADDED))] {
            assert!(!steam_applies(&game, true));
            assert!(!steam_applies(&game, false));
        }
    }

    #[test]
    fn availability_follows_each_games_state() {
        let fresh = local("Fresh", None, Some(10), None);
        let shortcut = local("Shortcut", Some(7), Some(11), Some(ADDED));
        let unknown = local("Unknown", None, None, None);
        let folder_only = Game { target: PathBuf::new(), ..local("Folder", None, None, None) };
        assert!(steam_applies(&fresh, true) && !steam_applies(&fresh, false));
        assert!(!steam_applies(&shortcut, true) && steam_applies(&shortcut, false));
        assert!(!steam_applies(&unknown, true));
        assert!(vibepollo_applies(&fresh, true) && !vibepollo_applies(&fresh, false));
        assert!(!vibepollo_applies(&shortcut, true) && vibepollo_applies(&shortcut, false));
        assert!(!vibepollo_applies(&folder_only, true));
        assert!(vibepollo_applies(&steam(4, None), true));
        assert!(!vibepollo_applies(&steam(5, Some(SYNCED)), false));
        assert!(vibepollo_applies(&steam(6, Some(ADDED)), false));
    }

    #[test]
    fn plan_splits_the_selection_by_target() {
        let games = vec![local("Fresh", None, Some(10), None), local("Shortcut", Some(7), Some(11), Some(ADDED)), steam(1, None), steam(2, Some(SYNCED)), local("Other", None, Some(12), None)];
        let keys: Vec<String> = games[..4].iter().map(Game::key).collect();
        let names = |list: &[Game]| list.iter().map(|game| game.name.clone()).collect::<Vec<_>>();
        let both = plan(&games, &keys, true, Target::Both);
        assert_eq!(names(&both.steam), ["Fresh"]);
        assert_eq!(names(&both.vibepollo), ["Fresh", "Steam 1"]);
        assert_eq!(both.total(), 3);
        let steam_only = plan(&games, &keys, true, Target::Steam);
        assert!(steam_only.vibepollo.is_empty() && steam_only.steam.len() == 1);
        let removal = plan(&games, &keys, false, Target::Both);
        assert_eq!((names(&removal.steam), names(&removal.vibepollo)), (vec!["Shortcut".to_owned()], vec!["Shortcut".to_owned()]));
        assert_eq!(plan(&games, &keys, false, Target::Vibepollo).steam.len(), 0);
        assert_eq!(plan(&games, &[], true, Target::Both).total(), 0);
    }

    #[test]
    fn empty_plans_explain_themselves() {
        assert_eq!(nothing_to_do(true, Target::Steam), "Nothing in this selection can be added to Steam.");
        assert_eq!(nothing_to_do(false, Target::Both), "Nothing in this selection can be removed from Steam or Vibepollo.");
    }
}
