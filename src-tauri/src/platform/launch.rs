use crate::{Game, Result};

/// Native games do not have a Win32 window to inspect. Ask before recording a successful launch.
pub fn test(game: &Game, ask: impl Fn(&str) -> Result<bool>, log: impl Fn(String)) -> Result<()> {
    if !game.target.is_file() || !crate::catalog::executable(&game.target) {
        return Err("Select an executable game file first.".into());
    }
    if game.steam_options.as_ref().is_some_and(|options| !options.is_empty()) {
        return Err("Test shortcuts with custom launch options in Steam.".into());
    }
    let mut command = if game.target.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) {
        let mut command = std::process::Command::new("wine");
        command.arg(&game.target);
        command
    } else {
        std::process::Command::new(&game.target)
    };
    log(format!("Launching {}", game.target.display()));
    let mut child = command.current_dir(&game.cwd).args(&game.args).spawn().map_err(|error| format!("Could not launch the game. Windows games require Wine. {error}"))?;
    let result = (|| {
        if !ask("menu")? {
            return Err("The main menu was not confirmed.".into());
        }
        loop {
            if let Some(status) = child.try_wait()? {
                return if status.success() { Ok(()) } else { Err(format!("The launcher exited with {status}.").into()) };
            }
            if !ask("close")? {
                return Err("Close the game before retrying.".into());
            }
            std::thread::sleep(std::time::Duration::from_millis(400));
        }
    })();
    if result.is_err() {
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
    result
}
