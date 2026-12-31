//! Host integration. Deck paths and commands always refer to SteamOS.
#[cfg(not(windows))]
pub mod processes;
use std::path::{Path, PathBuf};

pub fn games() -> String {
    #[cfg(windows)]
    let path = PathBuf::from(r"D:\Games");
    #[cfg(not(windows))]
    let path = dirs::home_dir().unwrap_or_default().join("Games");
    path.display().to_string()
}

pub fn open(path: &Path, editor: bool) -> crate::Result<()> {
    let program = if cfg!(windows) {
        if editor { "notepad.exe" } else { "explorer.exe" }
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let path = if cfg!(windows) { path.to_owned() } else { path.canonicalize()? };
    std::process::Command::new(program).arg(path).spawn()?;
    Ok(())
}

#[cfg(not(windows))]
pub fn instance(id: &str) -> Option<std::fs::File> {
    let dir = dirs::data_local_dir()?.join(id);
    std::fs::create_dir_all(&dir).ok()?;
    let file = std::fs::File::options().create(true).truncate(false).write(true).open(dir.join("instance.lock")).ok()?;
    file.try_lock().ok()?;
    Some(file)
}

#[cfg(not(windows))]
pub fn steam_root() -> crate::Result<PathBuf> {
    let home = dirs::home_dir().ok_or("Home folder not found.")?;
    let candidates = [
        dirs::data_local_dir().unwrap_or_else(|| home.join(".local/share")).join("Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
    ];
    std::env::var_os("FIT_STEAM_DIR")
        .map(PathBuf::from)
        .into_iter()
        .chain(candidates)
        .find(|path| path.join("config/loginusers.vdf").is_file())
        .ok_or_else(|| "Steam is not installed or signed in. Set FIT_STEAM_DIR if your library is in a custom location.".into())
}

pub fn steam_program(root: &Path) -> PathBuf {
    #[cfg(windows)]
    return root.join("steam.exe");
    #[cfg(target_os = "macos")]
    return root.join("Steam.AppBundle/Steam/Contents/MacOS/steam_osx");
    #[cfg(not(any(windows, target_os = "macos")))]
    if root.join("steam.sh").is_file() { root.join("steam.sh") } else { PathBuf::from("steam") }
}

pub const SSH: &str = if cfg!(windows) { "ssh.exe" } else { "ssh" };
pub const KEYGEN: &str = if cfg!(windows) { "ssh-keygen.exe" } else { "ssh-keygen" };
