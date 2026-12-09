use crate::Text;
use crate::{Game, Result, steam::hidden};
use std::os::windows::process::CommandExt;
use std::{
    process::{Command, Stdio},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::{HWND, LPARAM},
    UI::WindowsAndMessaging::{EnumWindows, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, IsHungAppWindow, IsWindowVisible, PostMessageW, WM_CLOSE},
};

struct Lookup {
    pid: u32,
    handle: HWND,
    title: String,
}

unsafe extern "system" fn find_window(hwnd: HWND, context: LPARAM) -> i32 {
    let lookup = unsafe { &mut *(context as *mut Lookup) };
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(hwnd, &raw mut pid) };
    if pid != lookup.pid || unsafe { IsWindowVisible(hwnd) } == 0 || unsafe { IsHungAppWindow(hwnd) } != 0 {
        return 1;
    }
    let length = unsafe { GetWindowTextLengthW(hwnd) };
    if length <= 0 {
        return 1;
    }
    let mut buffer = vec![0_u16; length as usize + 1];
    let written = unsafe { GetWindowTextW(hwnd, buffer.as_mut_ptr(), buffer.len() as i32) };
    if written <= 0 {
        return 1;
    }
    lookup.title = String::from_utf16_lossy(&buffer[..written as usize]);
    lookup.handle = hwnd;
    0
}

fn window(pid: u32) -> Option<(HWND, String)> {
    let mut lookup = Lookup { pid, handle: std::ptr::null_mut(), title: String::new() };
    unsafe { EnumWindows(Some(find_window), (&raw mut lookup) as LPARAM) };
    (!lookup.handle.is_null()).then_some((lookup.handle, lookup.title))
}

pub fn test(game: &Game, ask: impl Fn(&str) -> Result<bool>, log: impl Fn(String)) -> Result<()> {
    crate::compatibility::check(&game.target)?;
    if !game.target.is_file() || !game.target.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) {
        return Err("Choose an existing game executable before testing.".into());
    }
    let executable = game.target.file_name().ok_or("Missing launcher name.")?.to_string_lossy();
    let lookup = format!("IMAGENAME eq {executable}");
    let listing = hidden("tasklist.exe").args(["/FI", &lookup, "/FO", "CSV", "/NH"]).output().text()?;
    if !listing.status.success() {
        return Err("Could not check whether the game is already running.".into());
    }
    if String::from_utf8_lossy(&listing.stdout).to_ascii_lowercase().contains(&format!("\"{}\"", executable.to_ascii_lowercase())) {
        return Err("Close the existing game instance before testing.".into());
    }
    log(format!("Launching {}", game.target.display()));
    let mut command = Command::new(&game.target);
    if let Some(options) = &game.steam_options {
        if options.to_ascii_lowercase().contains("%command%") {
            return Err("This shortcut uses a Steam command substitution. Test it from Steam.".into());
        }
        if !options.is_empty() {
            command.raw_arg(options);
        }
    } else {
        command.args(&game.args);
    }
    let mut game_process = command.current_dir(&game.cwd).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map_err(|error| match error.raw_os_error() {
        Some(740 | 1223) => "Windows requires elevation for this executable. If the compatibility flag is clear, select a launcher that supports standard-user access.".into(),
        _ => error.to_string(),
    })?;
    let pid = game_process.id();
    let settings = crate::settings::current();
    let deadline = Instant::now() + Duration::from_secs(settings.window_timeout);
    let mut visible_since = None;
    let result = loop {
        if let Some(status) = game_process.try_wait().text()? {
            break Err(format!("The selected launcher exited before the game menu opened ({status}). Select the game executable in fit-import.json.").into());
        }
        if let Some((_, title)) = window(pid) {
            let lower = title.to_lowercase();
            if ["fatal error", "crash report", "application error", "setup wizard"].iter().any(|item| lower.contains(item)) {
                break Err(format!("The game displayed an error: {title}").into());
            }
            if !lower.contains("launcher") && !lower.contains("installer") {
                let since = visible_since.get_or_insert_with(Instant::now);
                if since.elapsed() >= Duration::from_secs(settings.settle_seconds) {
                    log(format!("Responsive window: {title}"));
                    break match ask("menu") {
                        Ok(true) if game_process.try_wait().text()?.is_none_or(|status| status.success()) => Ok(()),
                        Ok(_) => Err("The main menu was not confirmed.".into()),
                        Err(error) => Err(error),
                    };
                }
            } else {
                visible_since = None;
            }
        } else {
            visible_since = None;
        }
        if Instant::now() >= deadline {
            break Err(format!("No responsive game window appeared within {} seconds.", settings.window_timeout).into());
        }
        std::thread::sleep(Duration::from_millis(450));
    };
    if game_process.try_wait().text()?.is_none() {
        if let Some((handle, _)) = window(pid) {
            unsafe { PostMessageW(handle, WM_CLOSE, 0, 0) };
        }
        let grace = Instant::now() + Duration::from_secs(settings.close_grace);
        while Instant::now() < grace && game_process.try_wait().text()?.is_none() {
            std::thread::sleep(Duration::from_millis(350));
        }
        while game_process.try_wait().text()?.is_none() {
            if !ask("close")? {
                return Err("Test stopped. Close the game normally before retrying.".into());
            }
            std::thread::sleep(Duration::from_millis(800));
        }
    }
    result
}
