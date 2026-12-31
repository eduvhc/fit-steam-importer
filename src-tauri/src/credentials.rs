use crate::Result;
#[cfg(windows)]
#[path = "platform/windows_vault.rs"]
mod vault;
#[cfg(not(windows))]
#[path = "platform/unix_vault.rs"]
mod vault;
pub use vault::{delete_from, load_from, save_to};

pub const TARGET: &str = "Fit Steam Importer/Vibepollo";

pub const SGDB: &str = "Fit Steam Importer/SteamGridDB";

pub fn save(username: &str, password: &str) -> Result<()> {
    save_to(TARGET, username, password)
}
pub fn load() -> Option<(String, String)> {
    load_from(TARGET)
}
pub fn delete() -> Result<()> {
    delete_from(TARGET)
}
