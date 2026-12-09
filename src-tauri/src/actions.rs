use crate::{Game, Result, Shared, event, log, steam::Steam};

/// Steam shortcut edits shared by commands and jobs: closes idle Steam when allowed, then restarts it.
pub(crate) fn edit_steam(restart: bool, state: &Shared, edit: impl FnOnce(&Steam) -> Result<()>) -> Result<()> {
    let steam = Steam::locate()?;
    if state.lock()?.steam_vdf.as_ref() != Some(&steam.shortcuts) {
        return Err("The Steam account changed. Scan the folder again.".into());
    }
    let running = steam.running()?;
    if running {
        if !restart {
            return Err("Exit Steam or enable Restart idle Steam before changing this shortcut.".into());
        }
        log(state, "Closing idle Steam to update the shortcut…");
        steam.stop_idle()?;
    }
    let result = edit(&steam);
    if running {
        steam.restart()?;
        log(state, "Restarted Steam.");
    }
    result
}

pub fn remove_shortcuts(games: &[Game], restart: bool, state: &Shared) -> Result<()> {
    if games.iter().any(|game| game.shortcut_id.is_none() || game.app_id.is_some()) {
        return Err("Only Fit shortcuts can be removed from Steam.".into());
    }
    let mut removed = Vec::new();
    let result = edit_steam(restart, state, |steam| {
        let mut files = crate::undo::capture_steam(&steam.shortcuts, games)?;
        for game in games {
            steam.remove_shortcut(game)?;
            removed.push(game.clone());
        }
        files.after = std::fs::read(&steam.shortcuts).ok();
        crate::undo::keep_steam(state, files);
        Ok(())
    });
    for game in &removed {
        event(state, "steam-removed", Some(game), "Removed from Steam", "The shortcut and its artwork were deleted.");
    }
    result
}
