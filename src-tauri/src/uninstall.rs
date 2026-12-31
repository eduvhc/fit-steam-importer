use crate::{
    Game, Result, Text,
    steps::{StepId, Tracker},
    system::Processes,
};
use serde::Serialize;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Default, PartialEq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Item {
    pub kind: String,
    pub label: String,
    pub path: Option<PathBuf>,
    pub bytes: u64,
    pub optional: bool,
    pub save: bool,
    pub note: String,
}

#[derive(Clone, Debug, Default, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Plan {
    pub game: String,
    pub key: String,
    pub items: Vec<Item>,
    pub leftovers: Vec<Item>,
    pub total: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Places {
    pub roaming: Option<PathBuf>,
    pub local: Option<PathBuf>,
    pub my_games: Option<PathBuf>,
    pub saved_games: Option<PathBuf>,
    pub shader_caches: Vec<PathBuf>,
    pub start_menu: Vec<PathBuf>,
    pub desktop: Vec<PathBuf>,
}

impl Places {
    pub fn real() -> Self {
        let env = |name: &str| std::env::var_os(name).map(PathBuf::from);
        let home = env("USERPROFILE");
        let local = env("LOCALAPPDATA");
        let roaming = env("APPDATA");
        Places {
            my_games: home.as_ref().map(|home| home.join(r"Documents\My Games")),
            saved_games: home.as_ref().map(|home| home.join("Saved Games")),
            shader_caches: local
                .iter()
                .flat_map(|local| [local.join(r"NVIDIA\DXCache"), local.join(r"NVIDIA\GLCache"), local.join(r"AMD\DxCache"), local.join(r"AMD\VkCache"), local.join("D3DSCache")])
                .collect(),
            start_menu: roaming
                .iter()
                .map(|roaming| roaming.join(r"Microsoft\Windows\Start Menu\Programs"))
                .chain(env("ProgramData").map(|data| data.join(r"Microsoft\Windows\Start Menu\Programs")))
                .collect(),
            desktop: home.iter().map(|home| home.join("Desktop")).chain(env("PUBLIC").map(|public| public.join("Desktop"))).collect(),
            roaming,
            local,
        }
    }

    fn roots(&self) -> Vec<PathBuf> {
        [&self.roaming, &self.local, &self.my_games, &self.saved_games]
            .into_iter()
            .flatten()
            .cloned()
            .chain(self.shader_caches.iter().cloned())
            .chain(self.start_menu.iter().cloned())
            .chain(self.desktop.iter().cloned())
            .collect()
    }
}

pub fn normalize(name: &str) -> String {
    name.chars().filter(|c| !"™®©".contains(*c)).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub fn names(game: &Game) -> Vec<String> {
    let mut names: Vec<String> = [Some(game.name.as_str()), game.folder.file_name().and_then(|name| name.to_str())]
        .into_iter()
        .flatten()
        .map(normalize)
        .filter(|name| name.chars().filter(|c| c.is_alphanumeric()).count() >= 3)
        .collect();
    names.sort();
    names.dedup();
    names
}

fn is_link(path: &Path) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(path) else { return false };
    if metadata.file_type().is_symlink() {
        return true;
    }
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        false
    }
}

fn plain(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => path,
    }
}

fn inside(base: &Path, path: &Path) -> Result<PathBuf> {
    if std::fs::symlink_metadata(path).is_err() {
        return Err(format!("{} does not exist.", path.display()).into());
    }
    if is_link(path) {
        return Err(format!("{} is a link or junction. Fit only removes real folders.", path.display()).into());
    }
    let resolved = path.canonicalize().text()?;
    if resolved.parent().is_none() {
        return Err(format!("{} is a drive root.", path.display()).into());
    }
    let resolved = plain(resolved);
    let base = plain(base.canonicalize().text()?);
    if resolved == base || !resolved.starts_with(&base) {
        return Err(format!("{} is outside {}.", path.display(), base.display()).into());
    }
    Ok(resolved)
}

pub fn guard(root: &Path, path: &Path) -> Result<PathBuf> {
    if root.canonicalize().text()?.parent().is_none() {
        return Err("The games folder is a drive root. Choose a games folder inside a drive.".into());
    }
    inside(root, path)
}

pub fn guard_leftover(places: &Places, path: &Path) -> Result<PathBuf> {
    let roots = places.roots();
    roots.iter().find_map(|root| inside(root, path).ok()).ok_or_else(|| format!("{} is not in a place Fit cleans up.", path.display()).into())
}

pub fn size_of(path: &Path) -> u64 {
    walkdir::WalkDir::new(path)
        .follow_links(false)
        .into_iter()
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .filter_map(|entry| entry.metadata().ok())
        .map(|metadata| metadata.len())
        .sum()
}

fn has_saves(path: &Path) -> bool {
    walkdir::WalkDir::new(path)
        .max_depth(3)
        .into_iter()
        .filter_map(std::result::Result::ok)
        .any(|entry| entry.file_type().is_dir() && entry.file_name().to_string_lossy().to_lowercase().contains("save"))
}

fn children(dir: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(dir).map_or_default(|entries| entries.filter_map(std::result::Result::ok).map(|entry| entry.path()).collect())
}

fn named(path: &Path, names: &[String]) -> bool {
    path.file_name().and_then(|name| name.to_str()).is_some_and(|name| names.contains(&normalize(name)))
}

fn stem_named(path: &Path, names: &[String]) -> bool {
    let link = path.extension().and_then(|ext| ext.to_str()).is_some_and(|ext| ext.eq_ignore_ascii_case("lnk") || ext.eq_ignore_ascii_case("url"));
    link && path.file_stem().and_then(|stem| stem.to_str()).is_some_and(|stem| names.contains(&normalize(stem)))
}

fn leftover(label: &str, path: PathBuf, save: bool) -> Option<Item> {
    if is_link(&path) {
        return None;
    }
    let save = save || (path.is_dir() && has_saves(&path));
    Some(Item {
        kind: "leftover".into(),
        label: label.into(),
        bytes: size_of(&path),
        optional: true,
        save,
        note: if save { "Saves: removing this deletes your progress.".into() } else { String::new() },
        path: Some(path),
    })
}

pub fn leftovers(places: &Places, names: &[String]) -> Vec<Item> {
    let mut found = Vec::new();
    let folders: Vec<(&str, &Option<PathBuf>, bool)> =
        vec![("AppData (Roaming)", &places.roaming, false), ("AppData (Local)", &places.local, false), ("Documents\\My Games", &places.my_games, true), ("Saved Games", &places.saved_games, true)];
    for (label, place, saves) in folders {
        let Some(place) = place else { continue };
        for child in children(place).into_iter().filter(|child| child.is_dir() && !is_link(child)) {
            if named(&child, names) {
                found.extend(leftover(label, child, saves));
                continue;
            }
            for nested in children(&child).into_iter().filter(|nested| nested.is_dir() && named(nested, names)) {
                found.extend(leftover(label, nested, saves));
            }
        }
    }
    for place in &places.shader_caches {
        for child in children(place).into_iter().filter(|child| child.is_dir() && named(child, names)) {
            found.extend(leftover("Shader cache", child, false));
        }
    }
    for (label, list) in [("Start menu", &places.start_menu), ("Desktop", &places.desktop)] {
        for place in list {
            for child in children(place) {
                if stem_named(&child, names) || (label == "Start menu" && child.is_dir() && named(&child, names)) {
                    found.extend(leftover(label, child, false));
                }
            }
        }
    }
    found
}

pub struct Context<'a> {
    pub root: &'a Path,
    pub grid: Option<&'a Path>,
    pub collections: Vec<String>,
    pub on_deck: bool,
    pub places: &'a Places,
}

pub fn cover_file(root: &Path, game: &Game) -> PathBuf {
    let name: String = game.name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect();
    root.join("_covers").join(format!("{}.png", name.trim()))
}

fn grid_files(grid: &Path, id: u32) -> Vec<PathBuf> {
    let mut files = vec![grid.join(format!("{id}.json"))];
    for suffix in ["p", "", "_hero", "_logo", "_icon"] {
        for ext in ["png", "jpg", "jpeg", "webp"] {
            files.push(grid.join(format!("{id}{suffix}.{ext}")));
        }
    }
    files.into_iter().filter(|file| file.is_file()).collect()
}

pub fn plan(game: &Game, context: &Context) -> Result<Plan> {
    if game.app_id.is_some() {
        return Err("Steam games are uninstalled from Steam itself.".into());
    }
    let folder = guard(context.root, &game.folder)?;
    let mut items = vec![Item { kind: "folder".into(), label: "Game folder".into(), bytes: size_of(&folder), path: Some(folder), ..Item::default() }];
    if let Some(id) = game.shortcut_id {
        let art = context.grid.map_or_default(|grid| grid_files(grid, id));
        items.push(Item {
            kind: "steam".into(),
            label: "Steam shortcut and grid artwork".into(),
            bytes: art.iter().filter_map(|file| file.metadata().ok()).map(|metadata| metadata.len()).sum(),
            note: format!("Shortcut {id}, {} artwork file(s)", art.len()),
            ..Item::default()
        });
    }
    if game.vibepollo == Some(crate::vibepollo::ADDED) {
        let cover = cover_file(context.root, game);
        items.push(Item {
            kind: "vibepollo".into(),
            label: "Vibepollo app and Fit's cover".into(),
            bytes: cover.metadata().map_or(0, |metadata| metadata.len()),
            path: cover.is_file().then_some(cover),
            ..Item::default()
        });
    }
    if !context.collections.is_empty() {
        items.push(Item { kind: "collections".into(), label: "Collections".into(), note: context.collections.join(", "), ..Item::default() });
    }
    if context.on_deck {
        items.push(Item {
            kind: "deck".into(),
            label: "Steam Deck shortcut and artwork".into(),
            note: "Removed now if the Deck is reachable, otherwise on the next Deck sync.".into(),
            ..Item::default()
        });
    }
    items.push(Item { kind: "metadata".into(), label: "Fit's metadata and cache".into(), note: "Launch test, Deck exclusion and name cache entries.".into(), ..Item::default() });
    let total = items.iter().map(|item| item.bytes).sum();
    Ok(Plan { game: game.name.clone(), key: game.key(), items, leftovers: leftovers(context.places, &names(game)), total })
}

pub trait Trash {
    fn remove(&self, path: &Path, permanent: bool) -> Result<()>;
}

pub struct SystemTrash;

impl Trash for SystemTrash {
    fn remove(&self, path: &Path, permanent: bool) -> Result<()> {
        if permanent {
            return if path.is_dir() { std::fs::remove_dir_all(path).text() } else { std::fs::remove_file(path).text() };
        }
        recycle(path)
    }
}

#[cfg(windows)]
fn recycle(path: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::Shell::{FO_DELETE, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, SHFILEOPSTRUCTW, SHFileOperationW};
    let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut operation = SHFILEOPSTRUCTW {
        hwnd: std::ptr::null_mut(),
        wFunc: FO_DELETE,
        pFrom: from.as_ptr(),
        pTo: std::ptr::null(),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT) as _,
        fAnyOperationsAborted: 0,
        hNameMappings: std::ptr::null_mut(),
        lpszProgressTitle: std::ptr::null(),
    };
    let code = unsafe { SHFileOperationW(&raw mut operation) };
    if code != 0 || operation.fAnyOperationsAborted != 0 {
        return Err(format!("Windows could not move {} to the Recycle Bin (code {code}).", path.display()).into());
    }
    if path.exists() {
        return Err(format!("{} is still there after moving it to the Recycle Bin.", path.display()).into());
    }
    Ok(())
}

#[cfg(not(windows))]
fn recycle(path: &Path) -> Result<()> {
    #[cfg(target_os = "macos")]
    let status = std::process::Command::new("osascript")
        .args(["-e", "on run argv", "-e", "tell application \"Finder\" to delete (POSIX file (item 1 of argv) as alias)", "-e", "end run", "--"])
        .arg(path)
        .status()?;
    #[cfg(not(target_os = "macos"))]
    let status = std::process::Command::new("gio").args(["trash", "--"]).arg(path).status()?;
    if status.success() { Ok(()) } else { Err(format!("Could not move {} to Trash.", path.display()).into()) }
}

pub struct Actions<'a> {
    pub processes: &'a dyn Processes,
    pub trash: &'a dyn Trash,
    pub remove_steam: &'a dyn Fn(&Game) -> Result<()>,
    pub remove_vibepollo: &'a dyn Fn(&Game) -> Result<()>,
    pub forget: &'a dyn Fn(&Game) -> Result<Vec<String>>,
    pub deck: &'a dyn Fn(&Game) -> Result<String>,
}

pub struct Choice {
    pub leftovers: Vec<PathBuf>,
    pub permanent: bool,
}

pub fn running_image(processes: &dyn Processes, folder: &Path) -> Result<Option<String>> {
    let mut images: Vec<String> = walkdir::WalkDir::new(folder)
        .max_depth(4)
        .follow_links(false)
        .into_iter()
        .filter_map(std::result::Result::ok)
        .filter(|entry| entry.file_type().is_file() && (entry.path().extension().is_some_and(|ext| ext.eq_ignore_ascii_case("exe")) || crate::catalog::executable(entry.path())))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    images.sort();
    images.dedup();
    for image in images {
        if processes.is_running(&image)? {
            return Ok(Some(image));
        }
    }
    Ok(None)
}

pub fn execute(game: &Game, plan: &Plan, context: &Context, actions: &Actions, choice: &Choice, tracker: &mut Tracker) -> Result<u64> {
    let has = |kind: &str| plan.items.iter().any(|item| item.kind == kind);
    tracker.begin(StepId::Check, "")?;
    let folder = guard(context.root, &game.folder)?;
    if let Some(image) = running_image(actions.processes, &folder)? {
        return Err(format!("{image} is running. Close the game, then try again.").into());
    }
    let chosen: Vec<&Item> = plan.leftovers.iter().filter(|item| item.path.as_ref().is_some_and(|path| choice.leftovers.contains(path))).collect();
    if chosen.len() != choice.leftovers.len() {
        return Err("A chosen leftover is not in the preview. Open the preview again.".into());
    }
    tracker.detail(format!("Folder: {}", folder.display()));
    tracker.done("The game is closed");
    let mut freed = 0;
    if has("steam") {
        tracker.begin(StepId::Steam, "")?;
        (actions.remove_steam)(game)?;
        freed += plan.items.iter().filter(|item| item.kind == "steam").map(|item| item.bytes).sum::<u64>();
        tracker.done("Shortcut and artwork removed");
    } else {
        tracker.skip(StepId::Steam, "Not in Steam");
    }
    if has("vibepollo") {
        tracker.begin(StepId::Vibepollo, "")?;
        (actions.remove_vibepollo)(game)?;
        let cover = cover_file(context.root, game);
        if cover.is_file() {
            let bytes = cover.metadata().map_or(0, |metadata| metadata.len());
            actions.trash.remove(&inside(&context.root.join("_covers"), &cover)?, true)?;
            freed += bytes;
            tracker.detail(format!("Deleted {}", cover.display()));
        }
        tracker.done("App and cover removed");
    } else {
        tracker.skip(StepId::Vibepollo, "Not in Vibepollo");
    }
    tracker.begin(StepId::Forget, "")?;
    for line in (actions.forget)(game)? {
        tracker.detail(line);
    }
    tracker.done("Collections and Fit's data updated");
    if has("deck") {
        tracker.begin(StepId::DeckQueue, "")?;
        let summary = (actions.deck)(game)?;
        tracker.done(summary);
    } else {
        tracker.skip(StepId::DeckQueue, "Not on the Steam Deck");
    }
    tracker.begin(StepId::Folder, if choice.permanent { "Deleting permanently" } else { "Moving to the Recycle Bin" })?;
    let bytes = size_of(&folder);
    actions.trash.remove(&guard(context.root, &game.folder)?, choice.permanent)?;
    freed += bytes;
    tracker.done(format!("{} {}", crate::steps::bytes(bytes), if choice.permanent { "deleted" } else { "moved to the Recycle Bin" }));
    if chosen.is_empty() {
        tracker.skip(StepId::Leftovers, "None chosen");
        return Ok(freed);
    }
    tracker.begin(StepId::Leftovers, format!("0/{}", chosen.len()))?;
    let mut failed = Vec::new();
    for (index, item) in chosen.iter().enumerate() {
        tracker.checkpoint()?;
        let Some(path) = &item.path else { continue };
        match guard_leftover(context.places, path).and_then(|path| actions.trash.remove(&path, choice.permanent)) {
            Ok(()) => {
                freed += item.bytes;
                tracker.detail(format!("Removed {}", path.display()));
            }
            Err(error) => {
                tracker.detail(format!("Kept {}: {error}", path.display()));
                failed.push(path.display().to_string());
            }
        }
        tracker.progress(index + 1, chosen.len(), freed, format!("{}/{}", index + 1, chosen.len()));
    }
    if !failed.is_empty() {
        return Err(format!("{} leftover(s) could not be removed: {}", failed.len(), failed.join("; ")).into());
    }
    tracker.done(format!("{} leftover(s) removed", chosen.len()));
    Ok(freed)
}
