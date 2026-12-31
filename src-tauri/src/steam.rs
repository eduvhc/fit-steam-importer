use crate::Text;
use crate::{Game, Result};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::Command,
};
#[cfg(windows)]
use winreg::{RegKey, enums::HKEY_CURRENT_USER};

const EMPTY: &[u8] = b"\0shortcuts\0\x08\x08";

#[derive(Clone, Debug, Default)]
pub struct Shortcut {
    pub index: u32,
    pub id: u32,
    pub name: String,
    pub target: PathBuf,
    pub start_dir: PathBuf,
    pub options: String,
}

#[derive(Clone)]
pub struct Steam {
    pub root: PathBuf,
    pub shortcuts: PathBuf,
    pub processes: std::sync::Arc<dyn crate::system::Processes>,
}

enum Value {
    Object(Vec<(String, Value)>),
    Text(String, std::ops::Range<usize>),
    Number(u32),
    Other,
}

struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8]> {
        let end = self.offset.checked_add(count).ok_or("Invalid VDF length")?;
        let slice = self.bytes.get(self.offset..end).ok_or("Truncated Steam VDF")?;
        self.offset = end;
        Ok(slice)
    }

    fn text(&mut self) -> Result<String> {
        let length = self.bytes.get(self.offset..).and_then(|tail| tail.iter().position(|byte| *byte == 0)).ok_or("Unterminated Steam VDF string")?;
        let raw = self.take(length + 1)?;
        Ok(String::from_utf8_lossy(&raw[..length]).into_owned())
    }

    fn object(&mut self, depth: u8) -> Result<Vec<(String, Value)>> {
        if depth > 12 {
            return Err("Unexpected Steam VDF nesting".into());
        }
        let mut entries = Vec::new();
        loop {
            let kind = self.take(1)?[0];
            if kind == 8 {
                return Ok(entries);
            }
            let key = self.text()?;
            let value = match kind {
                0 => Value::Object(self.object(depth + 1)?),
                1 => {
                    let start = self.offset;
                    Value::Text(self.text()?, start..self.offset - 1)
                }
                2 => Value::Number(u32::from_le_bytes(self.take(4)?.try_into().map_err(|_| "shortcuts.vdf is truncated.".to_owned())?)),
                3 | 4 | 6 => {
                    self.take(4)?;
                    Value::Other
                }
                7 | 10 => {
                    self.take(8)?;
                    Value::Other
                }
                _ => return Err(format!("Unsupported Steam VDF value type {kind}").into()),
            };
            entries.push((key, value));
        }
    }
}

fn parse(data: &[u8]) -> Result<Vec<Shortcut>> {
    let mut reader = Reader { bytes: data, offset: 0 };
    let root = reader.object(0)?;
    if reader.offset != data.len() || !data.ends_with(&[8, 8]) {
        return Err("Invalid Steam shortcut file".into());
    }
    let [(key, Value::Object(rows))] = root.as_slice() else { return Err("Unexpected Steam VDF root".into()) };
    if key != "shortcuts" {
        return Err("Unexpected Steam VDF root".into());
    }
    rows.iter()
        .map(|(index, value)| {
            let Value::Object(fields) = value else { return Err("Invalid shortcut record".into()) };
            let text = |name| {
                fields
                    .iter()
                    .find_map(|(key, value)| {
                        if !key.eq_ignore_ascii_case(name) {
                            return None;
                        }
                        if let Value::Text(text, _) = value {
                            return Some(text.clone());
                        }
                        None
                    })
                    .unwrap_or_default()
            };
            let id = fields
                .iter()
                .find_map(|(key, value)| {
                    if key.eq_ignore_ascii_case("appid")
                        && let Value::Number(id) = value
                    {
                        return Some(*id);
                    }
                    None
                })
                .ok_or("Missing Steam shortcut ID")?;
            Ok(Shortcut {
                index: index.parse::<u32>().text()?,
                start_dir: PathBuf::from(text("StartDir").trim_matches('"')),
                options: text("LaunchOptions"),
                id,
                name: text("AppName"),
                target: PathBuf::from(text("Exe").trim_matches('"')),
            })
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(super) enum ShortcutEdit<'a> {
    Name(&'a str),
    Target(&'a Path),
}

fn edit_bytes(original: &[u8], game: &Game, edit: ShortcutEdit<'_>) -> Result<Vec<u8>> {
    let shortcuts = parse(original)?;
    let mut matching = shortcuts.iter().filter(|row| Some(row.id) == game.shortcut_id);
    let row = matching.next().ok_or("The shortcut no longer exists.")?;
    if matching.next().is_some() || row.name != game.name || clean_path(&row.target) != clean_path(&game.target) {
        return Err("The Steam shortcut changed. Scan again before updating it.".into());
    }
    let root = Reader { bytes: original, offset: 0 }.object(0)?;
    let [(_, Value::Object(records))] = root.as_slice() else {
        return Err("Invalid shortcuts root.".into());
    };
    let (_, Value::Object(fields)) = records.iter().find(|(index, _)| index == &row.index.to_string()).ok_or("Missing shortcut record.")? else {
        return Err("Invalid shortcut record.".into());
    };
    let mut edits = Vec::new();
    for (field, value) in fields {
        let Value::Text(previous, range) = value else { continue };
        let target = match edit {
            ShortcutEdit::Name(name) => {
                if field.eq_ignore_ascii_case("AppName") {
                    edits.push((range.clone(), name.to_owned()));
                }
                continue;
            }
            ShortcutEdit::Target(path) => path,
        };
        let path = if field.eq_ignore_ascii_case("exe") {
            target
        } else if field.eq_ignore_ascii_case("StartDir") && game.target.parent().is_some_and(|p| clean_path(p) == clean_path(Path::new(previous.trim_matches('"')))) {
            target.parent().ok_or("Missing executable folder.")?
        } else {
            continue;
        };
        edits.push((range.clone(), format!("\"{}\"", path.display())));
    }
    let mut data = original.to_vec();
    for (range, value) in edits.into_iter().rev() {
        data.splice(range, value.bytes());
    }
    if !parse(&data)?.iter().any(|entry| {
        entry.id == row.id
            && match edit {
                ShortcutEdit::Name(name) => entry.name == name && entry.target == row.target,
                ShortcutEdit::Target(target) => clean_path(&entry.target) == clean_path(target),
            }
    }) {
        return Err("The updated shortcut failed validation.".into());
    }
    Ok(data)
}

fn tracked_pids(log: &str) -> std::collections::BTreeSet<String> {
    let session = log.rfind("Client version:").map_or(log, |start| &log[start..]);
    let mut running = std::collections::BTreeSet::new();
    for line in session.lines() {
        if let Some((_, rest)) = line.split_once(" adding PID ")
            && rest.contains(" as a tracked process")
            && let Some(pid) = rest.split_whitespace().next()
        {
            running.insert(pid.to_owned());
        }
        for marker in [" no longer tracking PID ", " removing PID "] {
            if let Some((_, rest)) = line.split_once(marker)
                && let Some(pid) = rest.split(|c: char| !c.is_ascii_digit()).next()
            {
                running.remove(pid);
            }
        }
    }
    running
}

fn remove_record(original: &[u8], game: &Game) -> Result<Vec<u8>> {
    let shortcuts = parse(original)?;
    let row = shortcuts.iter().find(|row| Some(row.id) == game.shortcut_id).ok_or("The shortcut no longer exists.")?;
    if clean_path(&row.target) != clean_path(&game.target) {
        return Err("The Steam shortcut changed. Scan again before removing it.".into());
    }
    let mut reader = Reader { bytes: original, offset: 0 };
    if reader.take(1)? != [0] || reader.text()? != "shortcuts" {
        return Err("Unexpected Steam VDF root".into());
    }
    let mut data = EMPTY[..EMPTY.len() - 2].to_vec();
    let mut index = 0_u32;
    loop {
        if reader.take(1)?[0] == 8 {
            break;
        }
        let key = reader.text()?;
        let start = reader.offset;
        reader.object(1)?;
        if key == row.index.to_string() {
            continue;
        }
        data.push(0);
        data.extend_from_slice(index.to_string().as_bytes());
        data.push(0);
        data.extend_from_slice(&original[start..reader.offset]);
        index += 1;
    }
    data.extend_from_slice(&[8, 8]);
    let remaining = parse(&data)?;
    if remaining.len() + 1 != shortcuts.len() || remaining.iter().any(|entry| entry.id == row.id) {
        return Err("The updated shortcut file failed validation.".into());
    }
    Ok(data)
}

pub fn display_path(path: &Path) -> PathBuf {
    let fallback = if cfg!(windows) { PathBuf::from(path.to_string_lossy().replace('/', "\\")) } else { path.to_owned() };
    fs::canonicalize(&fallback).ok().and_then(|real| real.to_str().map(|text| PathBuf::from(text.strip_prefix(r"\\?\").unwrap_or(text)))).unwrap_or(fallback)
}

pub fn clean_path(path: &Path) -> String {
    if !cfg!(windows) && path.is_absolute() {
        return path.to_string_lossy().into_owned();
    }
    path.to_string_lossy().trim_start_matches(r"\\?\").replace('/', "\\").to_lowercase()
}

pub fn shortcut_id(game: &Game) -> u32 {
    crc32fast::hash(format!("\"{}\"{}", game.target.display(), game.name).as_bytes()) | 0x8000_0000
}

fn append_record(data: &mut Vec<u8>, index: u32, game: &Game) {
    fn key(data: &mut Vec<u8>, kind: u8, name: &str) {
        data.push(kind);
        data.extend_from_slice(name.as_bytes());
        data.push(0);
    }
    key(data, 0, &index.to_string());
    for (name, value) in [("appid", shortcut_id(game)), ("IsHidden", 0), ("AllowDesktopConfig", 1), ("AllowOverlay", 1), ("OpenVR", 0), ("Devkit", 0), ("DevkitOverrideAppID", 0), ("LastPlayTime", 0)]
    {
        key(data, 2, name);
        data.extend_from_slice(&value.to_le_bytes());
    }
    for (name, value) in [
        ("AppName", game.name.clone()),
        ("Exe", format!("\"{}\"", game.target.display())),
        ("StartDir", format!("\"{}\"", game.cwd.display())),
        ("LaunchOptions", game.args.join(" ")),
        ("icon", String::new()),
        ("ShortcutPath", String::new()),
        ("DevkitGameID", String::new()),
        ("FlatpakAppID", String::new()),
    ] {
        key(data, 1, name);
        data.extend_from_slice(value.as_bytes());
        data.push(0);
    }
    key(data, 0, "tags");
    data.extend_from_slice(&[8, 8]);
}

impl Steam {
    pub fn locate() -> Result<Self> {
        #[cfg(not(windows))]
        let (root, account) = (crate::platform::steam_root()?, 0_u32);
        #[cfg(windows)]
        let (root, account) = {
            let user = RegKey::predef(HKEY_CURRENT_USER);
            let steam = user.open_subkey(r"Software\Valve\Steam").map_err(|_| "Windows Steam is not installed for this user.")?;
            let root = display_path(Path::new(&steam.get_value::<String, _>("SteamPath").text()?));
            let account: u32 = steam.open_subkey("ActiveProcess").and_then(|key| key.get_value("ActiveUser")).unwrap_or(0);
            (root, account)
        };
        let account = if account != 0 {
            account
        } else {
            let users = fs::read_to_string(root.join("config/loginusers.vdf")).text()?;
            let mut id = None;
            let mut recent = Vec::new();
            for line in users.lines() {
                let quoted: Vec<_> = line.split('"').skip(1).step_by(2).collect();
                match quoted.as_slice() {
                    [value] if value.len() == 17 => id = value.parse::<u64>().ok(),
                    ["MostRecent", "1"] => {
                        if let Some(id) = id {
                            recent.push(id);
                        }
                    }
                    _ => {}
                }
            }
            (if let [id] = recent.as_slice() { Some(*id) } else { None })
                .and_then(|id| id.checked_sub(76_561_197_960_265_728))
                .and_then(|id| u32::try_from(id).ok())
                .ok_or("Sign in to Steam first so Fit can identify the account.")?
        };
        let config = root.join("userdata").join(account.to_string()).join("config");
        if !config.is_dir() {
            return Err("Steam account config folder was not found.".into());
        }
        Ok(Self { root, shortcuts: config.join("shortcuts.vdf"), processes: std::sync::Arc::new(crate::system::HostProcesses) })
    }

    pub fn at(root: PathBuf, account: u32, processes: std::sync::Arc<dyn crate::system::Processes>) -> Self {
        let shortcuts = root.join("userdata").join(account.to_string()).join("config").join("shortcuts.vdf");
        Self { root, shortcuts, processes }
    }

    fn raw(&self) -> Result<Vec<u8>> {
        match fs::read(&self.shortcuts) {
            Ok(data) => Ok(data),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(EMPTY.to_vec()),
            Err(error) => Err(error.into()),
        }
    }

    pub fn installed(&self) -> Result<Vec<Shortcut>> {
        parse(&self.raw()?)
    }

    pub fn running(&self) -> Result<bool> {
        self.processes.is_running("steam.exe").map_err(|error| format!("Could not check whether Steam is running: {error}").into())
    }

    pub fn stop_idle(&self) -> Result<()> {
        let log = fs::read_to_string(self.root.join("logs/gameprocess_log.txt")).unwrap_or_default();
        let running = tracked_pids(&log);
        let pids = self.processes.pids().map_err(|error| format!("Could not check for running games: {error}"))?;
        if pids.iter().any(|pid| running.contains(pid)) {
            return Err("Steam is tracking a running game. Close it before importing.".into());
        }
        self.processes.start(&crate::platform::steam_program(&self.root), &["-shutdown"])?;
        for _ in 0..28 {
            if !self.running()? {
                return Ok(());
            }
            std::thread::sleep(std::time::Duration::from_millis(450));
        }
        Err("Steam did not exit normally. Its library was not edited.".into())
    }

    pub fn restart(&self) -> Result<()> {
        self.processes.start(&crate::platform::steam_program(&self.root), &[])
    }

    fn save_shortcuts(&self, original: &[u8], data: &[u8]) -> Result<()> {
        let config = self.shortcuts.parent().ok_or("Missing Steam config folder.")?;
        if self.running()? || self.raw()? != original {
            return Err("Steam changed before saving. Retry with Steam closed.".into());
        }
        if self.shortcuts.metadata().is_ok_and(|m| m.permissions().readonly()) {
            return Err("Steam shortcuts are read-only. Check the file permissions.".into());
        }
        if self.shortcuts.is_file() {
            crate::system::write_bytes(config.join("shortcuts.vdf.pre-fit-import.bak"), original).text()?;
        }
        let mut temporary = tempfile::NamedTempFile::new_in(config).text()?;
        temporary.write_all(data).text()?;
        temporary.as_file().sync_all().text()?;
        temporary.persist(&self.shortcuts).text()?;
        Ok(())
    }

    pub(super) fn edit_shortcut(&self, game: &Game, edit: ShortcutEdit<'_>) -> Result<()> {
        let original = self.raw()?;
        let updated = edit_bytes(&original, game, edit)?;
        self.save_shortcuts(&original, &updated)
    }

    pub fn remove_shortcut(&self, game: &Game) -> Result<()> {
        let original = self.raw()?;
        let updated = remove_record(&original, game)?;
        self.save_shortcuts(&original, &updated)?;
        if let Some(grid) = self.shortcuts.parent().map(|config| config.join("grid")) {
            let id = game.shortcut_id.unwrap_or_default();
            let _ = fs::remove_file(grid.join(format!("{id}.json")));
            for suffix in ["p", "", "_hero", "_logo", "_icon"] {
                for ext in ["png", "jpg", "jpeg", "webp"] {
                    let _ = fs::remove_file(grid.join(format!("{id}{suffix}.{ext}")));
                }
            }
        }
        Ok(())
    }

    pub fn commit(&self, ready: &[(Game, Vec<crate::catalog::Art>)]) -> Result<Vec<String>> {
        let original = self.raw()?;
        let current = parse(&original)?;
        let mut next = current.iter().map(|row| row.index).max().map_or(0, |index| index.saturating_add(1));
        let mut data = original[..original.len() - 2].to_vec();
        let mut games: Vec<(&Game, &[crate::catalog::Art])> = Vec::new();
        for (game, art) in ready {
            if current.iter().any(|row| clean_path(&row.target) == clean_path(&game.target) || crate::catalog::normalized(&row.name) == crate::catalog::normalized(&game.name)) {
                continue;
            }
            let id = shortcut_id(game);
            if current.iter().any(|row| row.id == id) || games.iter().any(|(other, _)| shortcut_id(other) == id) {
                return Err(format!("Shortcut ID collision for {}.", game.name).into());
            }
            append_record(&mut data, next, game);
            next = next.checked_add(1).ok_or("Steam shortcut index overflow")?;
            games.push((game, art));
        }
        if games.is_empty() {
            return Ok(Vec::new());
        }
        data.extend_from_slice(&[8, 8]);
        let verified = parse(&data)?;
        if verified.len() != current.len() + games.len() {
            return Err("Steam shortcut validation failed.".into());
        }
        if self.running()? || self.raw()? != original {
            return Err("Steam changed while the import was being prepared. Retry after exiting Steam.".into());
        }
        let config = self.shortcuts.parent().ok_or("Missing Steam config folder.")?;
        let grid = config.join("grid");
        fs::create_dir_all(&grid).text()?;
        let mut written = Vec::new();
        let result = (|| -> Result<()> {
            for (game, images) in &games {
                for image in *images {
                    let file = grid.join(format!("{}{}", shortcut_id(game), image.suffix));
                    match fs::OpenOptions::new().create_new(true).write(true).open(&file) {
                        Ok(mut output) => {
                            written.push(file);
                            output.write_all(&image.bytes).text()?;
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                        Err(error) => return Err(error.into()),
                    }
                }
            }
            self.save_shortcuts(&original, &data)
        })();
        if let Err(error) = result {
            for file in written {
                let _ = fs::remove_file(file);
            }
            return Err(error);
        }
        Ok(games.into_iter().map(|(game, _)| game.name.clone()).collect())
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LibraryApp {
    pub id: u32,
    pub name: String,
    pub install_dir: PathBuf,
}

fn vdf_values<'a>(text: &'a str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let quoted: Vec<&'a str> = line.split('"').skip(1).step_by(2).collect();
            match quoted.as_slice() {
                [name, value] if name.eq_ignore_ascii_case(key) => Some(value.replace(r"\\", r"\")),
                _ => None,
            }
        })
        .collect()
}

pub fn parse_manifest(text: &str, library: &Path) -> Option<LibraryApp> {
    let first = |key| vdf_values(text, key).into_iter().next();
    let id = first("appid")?.parse().ok()?;
    let name = first("name")?;
    let flags: u32 = first("StateFlags").and_then(|flags| flags.parse().ok()).unwrap_or(0);
    let tool = ["Steamworks Common Redistributables", "Steam Linux Runtime", "Proton", "SteamVR"].iter().any(|prefix| name.starts_with(prefix));
    if flags & 4 == 0 || tool {
        return None;
    }
    let install_dir = library.join("steamapps").join("common").join(first("installdir")?);
    Some(LibraryApp { id, name, install_dir })
}

impl Steam {
    pub fn library_apps(&self) -> Vec<LibraryApp> {
        let folders = fs::read_to_string(self.root.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
        let mut libraries: Vec<PathBuf> = vdf_values(&folders, "path").into_iter().map(PathBuf::from).collect();
        if libraries.is_empty() {
            libraries.push(self.root.clone());
        }
        let mut apps = Vec::new();
        for library in libraries {
            let Ok(entries) = fs::read_dir(library.join("steamapps")) else { continue };
            for entry in entries.filter_map(std::result::Result::ok) {
                let file = entry.file_name().to_string_lossy().to_ascii_lowercase();
                if !file.starts_with("appmanifest_") || !std::path::Path::new(&file).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("acf")) {
                    continue;
                }
                let Ok(text) = fs::read_to_string(entry.path()) else { continue };
                if let Some(app) = parse_manifest(&text, &library)
                    && !apps.iter().any(|known: &LibraryApp| known.id == app.id)
                {
                    apps.push(app);
                }
            }
        }
        apps.sort_by_key(|app| app.name.to_lowercase());
        apps
    }

    pub fn library_asset(&self, id: u32, names: &[&str]) -> Option<PathBuf> {
        let cache = self.root.join("appcache").join("librarycache");
        let folder = cache.join(id.to_string());
        let mut folders = vec![folder.clone()];
        folders.extend(fs::read_dir(&folder).into_iter().flatten().filter_map(std::result::Result::ok).map(|entry| entry.path()).filter(|path| path.is_dir()));
        names.iter().find_map(|name| folders.iter().map(|folder| folder.join(name)).chain([cache.join(format!("{id}_{name}"))]).find(|file| file.is_file()))
    }

    pub fn library_cover(&self, id: u32) -> Option<PathBuf> {
        self.library_asset(id, &["library_600x900.jpg", "library_capsule.jpg"])
    }
}

pub fn hidden(executable: impl AsRef<std::ffi::OsStr>) -> Command {
    let process = Command::new(executable);
    #[cfg(windows)]
    let process = {
        let mut process = process;
        process.creation_flags(0x0800_0000);
        process
    };
    process
}

#[cfg(test)]
mod retarget_tests {
    use super::*;

    #[test]
    fn updating_one_launcher_preserves_other_shortcuts_and_artwork_ids() {
        let root = Path::new(r"D:\Games");
        let game = |name: &str| Game::new(name.into(), root.join(format!("{name}.exe")), root.into(), 123, vec!["-dx12".into()]);
        let mut chosen = game("First");
        let other = game("Second");
        let mut data = EMPTY[..EMPTY.len() - 2].to_vec();
        append_record(&mut data, 0, &chosen);
        append_record(&mut data, 1, &other);
        data.extend_from_slice(&[8, 8]);
        chosen.shortcut_id = Some(shortcut_id(&chosen));
        let target = root.join(r"bin\Alternate.exe");
        let renamed = edit_bytes(&data, &chosen, ShortcutEdit::Name("Étoile ★")).unwrap();
        let renamed_rows = parse(&renamed).unwrap();
        assert_eq!(renamed_rows[0].name, "Étoile ★");
        assert_eq!(renamed_rows[0].id, chosen.shortcut_id.unwrap());
        assert_eq!(renamed_rows[0].target, chosen.target);
        assert_eq!(renamed_rows[1].name, other.name);
        let updated = edit_bytes(&data, &chosen, ShortcutEdit::Target(&target)).unwrap();
        let rows = parse(&updated).unwrap();
        assert_eq!(rows[0].target, target);
        assert_eq!(rows[0].id, chosen.shortcut_id.unwrap());
        assert_eq!(rows[1].target, other.target);
        let mut expected = EMPTY[..EMPTY.len() - 2].to_vec();
        append_record(&mut expected, 1, &other);
        expected.extend_from_slice(&[8, 8]);
        assert!(updated.ends_with(&expected[EMPTY.len() - 2..]));
        assert!(edit_bytes(&updated, &chosen, ShortcutEdit::Target(&target)).is_err());
    }
}

#[cfg(test)]
mod library_tests {
    use super::*;

    #[test]
    fn manifests_list_installed_games_only() {
        let library = Path::new(r"D:\SteamLibrary");
        let game = "\"AppState\"\n{\n\t\"appid\"\t\t\"1874880\"\n\t\"name\"\t\t\"Arma Reforger\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Arma Reforger\"\n}";
        assert_eq!(parse_manifest(game, library), Some(LibraryApp { id: 1_874_880, name: "Arma Reforger".into(), install_dir: library.join("steamapps/common/Arma Reforger") }));
        assert_eq!(parse_manifest(&game.replace("\"4\"", "\"1026\""), library), None);
        assert_eq!(parse_manifest(&game.replace("Arma Reforger\"\n\t\"State", "Steamworks Common Redistributables\"\n\t\"State"), library), None);
    }
}

#[cfg(test)]
mod removal_tests {
    use super::*;

    #[test]
    fn removing_a_shortcut_keeps_the_others_and_reindexes() {
        let root = Path::new(r"D:\Games");
        let game = |name: &str| Game::new(name.into(), root.join(format!("{name}.exe")), root.into(), 1, Vec::new());
        let mut first = game("First");
        let second = game("Second");
        let mut data = EMPTY[..EMPTY.len() - 2].to_vec();
        append_record(&mut data, 0, &first);
        append_record(&mut data, 1, &second);
        data.extend_from_slice(&[8, 8]);
        first.shortcut_id = Some(shortcut_id(&first));
        let rows = parse(&remove_record(&data, &first).unwrap()).unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].name, "Second");
        assert_eq!(rows[0].index, 0);
        let mut expected = EMPTY[..EMPTY.len() - 2].to_vec();
        append_record(&mut expected, 0, &second);
        expected.extend_from_slice(&[8, 8]);
        assert_eq!(remove_record(&data, &first).unwrap(), expected);
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    #[cfg(windows)]
    fn display_paths_use_backslashes_and_real_casing() {
        let folder = tempfile::tempdir().unwrap();
        fs::create_dir(folder.path().join("Steam")).unwrap();
        let mixed = folder.path().join("steam").to_string_lossy().replace('\\', "/");
        let shown = display_path(Path::new(&mixed)).to_string_lossy().into_owned();
        assert!(!shown.contains('/') && !shown.starts_with(r"\\?\") && shown.ends_with(r"\Steam"));
        assert_eq!(display_path(Path::new("c:/missing/x")), PathBuf::from(r"c:\missing\x"));
    }

    #[test]
    fn library_cover_finds_hashed_cache_folders() {
        let root = tempfile::tempdir().unwrap();
        let steam = Steam { root: root.path().to_owned(), shortcuts: root.path().join("shortcuts.vdf"), processes: std::sync::Arc::new(crate::fakes::FakeProcesses::default()) };
        let hashed = root.path().join("appcache/librarycache/42/5efba891");
        fs::create_dir_all(&hashed).unwrap();
        assert_eq!(steam.library_cover(42), None);
        fs::write(hashed.join("library_capsule.jpg"), "x").unwrap();
        assert_eq!(steam.library_cover(42), Some(hashed.join("library_capsule.jpg")));
        fs::write(root.path().join("appcache/librarycache/42/library_600x900.jpg"), "x").unwrap();
        assert_eq!(steam.library_cover(42), Some(root.path().join("appcache/librarycache/42/library_600x900.jpg")));
    }
}

#[cfg(test)]
mod process_tests {
    use super::*;

    #[test]
    fn only_games_tracked_since_the_last_steam_start_count() {
        let log = "[1] AppID 1 adding PID 100 as a tracked process\n[2] Client version: 5\n[3] AppID 2 adding PID 200 as a tracked process\n[4] AppID 3 adding PID 300 as a tracked process\n[5] AppID 3 no longer tracking PID 300, exit code 0\n";
        assert_eq!(tracked_pids(log).into_iter().collect::<Vec<_>>(), ["200"]);
        assert!(tracked_pids("[1] Client version: 5\n").is_empty());
    }
}
