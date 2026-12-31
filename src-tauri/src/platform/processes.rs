use crate::{Result, Text};
use std::path::Path;

fn list() -> Result<Vec<(String, String)>> {
    let output = std::process::Command::new("ps").args(["-A", "-o", "pid=,comm="]).output().text()?;
    if !output.status.success() {
        return Err("Could not list running programs.".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .filter_map(|line| {
            let (pid, command) = line.trim().split_once(char::is_whitespace)?;
            let name = Path::new(command.trim()).file_name()?.to_string_lossy().to_lowercase();
            Some((pid.to_owned(), name))
        })
        .collect())
}

pub fn running(image: &str) -> Result<bool> {
    let image = image.to_lowercase();
    Ok(list()?.iter().any(|(_, name)| name == &image || (image == "steam.exe" && matches!(name.as_str(), "steam" | "steam_osx" | "steam.sh"))))
}
pub fn pids() -> Result<Vec<String>> {
    Ok(list()?.into_iter().map(|(pid, _)| pid).collect())
}
