use crate::Result;
use std::{io::ErrorKind, path::Path};
use winreg::{enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_QUERY_VALUE, KEY_SET_VALUE}, RegKey};

const LAYERS: &str = r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
const ALL_USERS: &str = "The all-users administrator flag is enabled. In File Explorer, open the executable's Properties → Compatibility → Change settings for all users, then clear Run this program as an administrator.";

fn flags(hive: &RegKey, target: &Path) -> Result<String> {
    match hive.open_subkey(LAYERS).and_then(|key| key.get_value(target.as_os_str())) {
        Ok(value) => Ok(value),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(e) => Err(format!("Could not read Windows compatibility settings: {e}")),
    }
}

fn is_admin(flag: &str) -> bool { flag.eq_ignore_ascii_case("RUNASADMIN") }

pub fn admin_flags(target: &Path) -> Result<(bool, bool)> {
    let enabled = |hive| flags(&RegKey::predef(hive), target).map(|value| value.split_whitespace().any(is_admin));
    Ok((enabled(HKEY_CURRENT_USER)?, enabled(HKEY_LOCAL_MACHINE)?))
}

pub fn check(target: &Path) -> Result<()> {
    let (user, machine) = admin_flags(target)?;
    if user { return Err("Run as administrator is enabled for this executable. Right-click the game and choose Remove administrator flag.".into()); }
    if machine { return Err(ALL_USERS.into()); }
    Ok(())
}

pub fn clear_user_flag(target: &Path) -> Result<String> {
    if !target.is_file() || !target.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) {
        return Err("Select a game executable first.".into());
    }
    let user = RegKey::predef(HKEY_CURRENT_USER);
    let machine = flags(&RegKey::predef(HKEY_LOCAL_MACHINE), target)?;
    let mut message = "The current-user administrator flag is already clear.".to_string();
    if flags(&user, target)?.split_whitespace().any(is_admin) {
        let key = user.open_subkey_with_flags(LAYERS, KEY_QUERY_VALUE | KEY_SET_VALUE).map_err(|e| e.to_string())?;
        let current: String = key.get_value(target.as_os_str()).map_err(|e| e.to_string())?;
        let remaining: Vec<_> = current.split_whitespace().filter(|flag| !is_admin(flag)).collect();
        if remaining.iter().all(|flag| matches!(*flag, "~" | "#" | "!")) {
            key.delete_value(target.as_os_str()).map_err(|e| e.to_string())?;
        } else {
            key.set_value(target.as_os_str(), &remaining.join(" ")).map_err(|e| e.to_string())?;
        }
        message = "Removed Run as administrator for your Windows account.".into();
    }
    if machine.split_whitespace().any(is_admin) { message.push(' '); message.push_str(ALL_USERS); }
    Ok(message)
}
