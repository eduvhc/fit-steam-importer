//! Send to Deck: copies a game folder from the PC to the Deck and keeps the copy in step.
//!
//! How it stays safe when things go wrong:
//! - Only what differs is sent. A file counts as the same when its size and modified time match,
//!   so a copy that stopped half way picks up where it left off.
//! - Small files go in one tar stream. tar sets a file's time only after its data is written, so a
//!   file cut off by a dropped link never looks finished and is sent again.
//! - Big files are written to `<name>.fit-part` and renamed only when complete, so the Deck never
//!   sees half a file. A dropped link, a closed Fit or a PC that shuts down keeps the part, and the
//!   next send continues from it. The last [`RESUME_MARGIN`] bytes of a part are sent again, because
//!   a Deck that lost power may have kept the file length without the data.
//! - Free space is checked before anything is written, counting what the copy already holds.
//! - The game is never updated while it runs on the Deck.
use crate::{Result, Text};
use std::{collections::BTreeMap, io::Write, path::Path};

mod manifest;
mod remote;
#[cfg(test)]
mod tests;
mod transfer;
pub use manifest::*;
pub use remote::*;
pub use transfer::*;

/// Where copies live on the Deck, under the user's home folder.
pub const ROOT: &str = "Games/Fit";
/// Marks shortcuts Fit made for copied games, apart from its streaming shortcuts.
pub const MARKER: &str = "fit-steam-importer-copy";
pub const PART: &str = ".fit-part";
/// Files at least this big are sent on their own and can resume.
#[cfg(not(test))]
pub const BIG: u64 = 32 * 1024 * 1024;
#[cfg(not(test))]
pub const RESUME_MARGIN: u64 = 64 * 1024 * 1024;
#[cfg(not(test))]
const TICK: u64 = 4 * 1024 * 1024;
#[cfg(test)]
pub const BIG: u64 = 1024 * 1024;
#[cfg(test)]
pub const RESUME_MARGIN: u64 = 256 * 1024;
#[cfg(test)]
const TICK: u64 = 64 * 1024;
/// Free space the Deck keeps after a copy.
pub const SLACK: u64 = 1024 * 1024 * 1024;
const CHUNK: usize = 1024 * 1024;

/// The Deck side of a copy. [`SshRemote`] runs it over ssh; tests use an in-memory Deck.
pub trait Deck {
    fn home(&self) -> Result<String>;
    /// Every file below [`ROOT`].
    fn listing(&self) -> Result<Vec<u8>>;
    fn free(&self) -> Result<u64>;
    fn delete(&self, game: &str, rels: &[String]) -> Result<()>;
    /// Sends small files as a tar stream into the game folder.
    fn untar(&self, game: &str, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<()>;
    /// Writes `<rel>.fit-part` from `offset`, then renames it to `rel` with its time once it holds `size` bytes.
    fn append(&self, game: &str, rel: &str, offset: u64, entry: Entry, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<()>;
    fn remove_game(&self, game: &str) -> Result<()>;
    /// Whether the copied game runs on the Deck: a process started by Steam for its app ID, or one
    /// running from its folder (as Proton shows it, with either kind of slash).
    fn running(&self, game: &str, appid: u32) -> Result<bool>;
    /// SHA-256 of files in the game folder, by path. Missing files are left out.
    fn hashes(&self, game: &str, rels: &[String]) -> Result<BTreeMap<String, String>>;
}

/// The app ID Steam gives a shortcut: from its quoted executable and its name.
pub fn appid(exe: &str, title: &str) -> u32 {
    crc32fast::hash(format!("{exe}{title}").as_bytes()) | 0x8000_0000
}

fn quoted(path: &str) -> String {
    format!("\"{path}\"")
}

/// The Deck shortcut for a copied game.
pub fn shortcut(home: &str, game: &str, title: &str, exe_rel: &str, start_rel: &str, args: &str, collection: &str) -> crate::deck::Fields {
    use crate::deck::Node;
    let base = format!("{home}/{ROOT}/{game}");
    let exe = quoted(&format!("{base}/{exe_rel}"));
    let start = quoted(&if start_rel.is_empty() { base.clone() } else { format!("{base}/{start_rel}") });
    let str = |key: &str, value: &str| (key.to_owned(), Node::Str(value.to_owned()));
    let int = |key: &str, value: u32| (key.to_owned(), Node::Int(value));
    vec![
        int("appid", appid(&exe, title)),
        str("AppName", title),
        str("Exe", &exe),
        str("StartDir", &start),
        str("icon", ""),
        str("ShortcutPath", ""),
        str("LaunchOptions", args),
        int("IsHidden", 0),
        int("AllowDesktopConfig", 1),
        int("AllowOverlay", 1),
        int("OpenVR", 0),
        int("Devkit", 0),
        str("DevkitGameID", MARKER),
        int("DevkitOverrideAppID", 0),
        int("LastPlayTime", 0),
        str("FlatpakAppID", ""),
        ("tags".into(), Node::Obj(vec![("0".into(), Node::Str(collection.into()))])),
    ]
}

fn text_field<'a>(fields: &'a [(String, crate::deck::Node)], name: &str) -> Option<&'a str> {
    fields.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).and_then(|(_, node)| match node {
        crate::deck::Node::Str(text) => Some(text.as_str()),
        _ => None,
    })
}

fn copy_of(fields: &[(String, crate::deck::Node)], home: &str, game: &str) -> bool {
    text_field(fields, "DevkitGameID") == Some(MARKER) && text_field(fields, "Exe").is_some_and(|exe| exe.starts_with(&format!("\"{home}/{ROOT}/{game}/")))
}

/// Puts `wanted` in place of the game's old copy shortcut, or removes it when `wanted` is None.
/// Keeps Steam's own fields when nothing Fit owns changed. Returns None when nothing changes.
pub fn place_shortcut(entries: &[crate::deck::Fields], home: &str, game: &str, wanted: Option<crate::deck::Fields>) -> Option<Vec<crate::deck::Fields>> {
    let old: Vec<&crate::deck::Fields> = entries.iter().filter(|fields| copy_of(fields, home, game)).collect();
    let steam = |fields: &crate::deck::Fields| fields.iter().filter(|(key, _)| !key.eq_ignore_ascii_case("LastPlayTime") && !key.eq_ignore_ascii_case("sortas")).cloned().collect::<Vec<_>>();
    if let (Some(wanted), [one]) = (&wanted, old.as_slice())
        && steam(one) == steam(wanted)
    {
        return None;
    }
    if wanted.is_none() && old.is_empty() {
        return None;
    }
    let mut next: Vec<crate::deck::Fields> = entries.iter().filter(|fields| !copy_of(fields, home, game)).cloned().collect();
    next.extend(wanted);
    Some(next)
}

/// Turns Proton on for a shortcut in the Deck's config.vdf. None when it is already set or the file has no CompatToolMapping.
pub fn compat(config: &str, appid: u32) -> Option<String> {
    let lower = config.to_ascii_lowercase();
    let start = lower.find("\"compattoolmapping\"")?;
    let open = start + config[start..].find('{')?;
    if config[open..].contains(&format!("\"{appid}\"")) {
        return None;
    }
    let entry = format!("\n\t\t\t\t\t\"{appid}\"\n\t\t\t\t\t{{\n\t\t\t\t\t\t\"name\"\t\t\"proton_experimental\"\n\t\t\t\t\t\t\"config\"\t\t\"\"\n\t\t\t\t\t\t\"priority\"\t\t\"250\"\n\t\t\t\t\t}}");
    Some(format!("{}{entry}{}", &config[..=open], &config[open + 1..]))
}

/// Keeps the Deck from sleeping while Fit copies to it. A sleep lock over SSH needs a password, so
/// the lock runs as a user service, which logind allows. It lasts while any command works in
/// ~/Games/Fit, plus two minutes, so it ends by itself when the copy ends, Fit stops or the PC goes
/// away, and never keeps the Deck awake for good. Starting it again while it runs does nothing.
pub fn keep_awake_script() -> String {
    // `[G]` keeps the watch from finding its own command line (see `deck::GAME_RUNNING`).
    // `$$` because systemd expands `$name` in a unit's command line before the shell sees it.
    let watch = "idle=0; while [ $$idle -lt 120 ]; do sleep 10; if pgrep -f '[G]ames/Fit/' >/dev/null; then idle=0; else idle=$$((idle+10)); fi; done";
    let quoted = format!("'{}'", watch.replace('\'', "'\\''"));
    format!(
        "systemctl --user is-active --quiet fit-copying || systemd-run --user --quiet --collect -u fit-copying systemd-inhibit --what=sleep:idle --who='Fit Steam Importer' --why='Copying a game from the PC' --mode=block sh -c {quoted} >/dev/null 2>&1; systemctl --user is-active --quiet fit-copying && echo awake || echo no"
    )
}

/// How a copied game starts on the Deck: the fields its tile needs.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Launch {
    pub exe: String,
    pub start: String,
    pub args: String,
}

/// The launch fields of a copy in `~/Games/Fit/<game>`.
pub fn launch(home: &str, game: &str, exe_rel: &str, start_rel: &str, args: &str) -> Launch {
    let fields = shortcut(home, game, "", exe_rel, start_rel, args, "");
    let get = |name: &str| text_field(&fields, name).unwrap_or_default().to_owned();
    Launch { exe: get("Exe"), start: get("StartDir"), args: get("LaunchOptions") }
}

/// One game with a copy, as the tiles need it. `launch` is set only while the copy is complete.
pub struct TileWant {
    pub game: String,
    pub title: String,
    pub launch: Option<Launch>,
    pub collection: String,
}

/// What `tiles` decided: the new shortcut list when it changed, and the app IDs that need Proton
/// turned on or off.
#[derive(Debug, Default, PartialEq)]
pub struct Tiles {
    pub entries: Option<Vec<crate::deck::Fields>>,
    pub proton_on: Vec<u32>,
    pub proton_off: Vec<u32>,
}

fn set_text(fields: &mut crate::deck::Fields, name: &str, value: &str) {
    if let Some((_, node)) = fields.iter_mut().find(|(key, _)| key.eq_ignore_ascii_case(name)) {
        *node = crate::deck::Node::Str(value.to_owned());
    }
}

fn plays_a_copy(fields: &[(String, crate::deck::Node)], home: &str) -> bool {
    text_field(fields, "Exe").is_some_and(|exe| exe.starts_with(&format!("\"{home}/{ROOT}/")))
}

/// Puts the Deck's tiles in step with the copies. Every game gets one way to play it:
///
/// - `shared` (one tile per game): a complete copy takes over the game's streaming tile, which then
///   starts the copy with Proton. A game that does not stream gets a tile of its own for the copy.
/// - not `shared` (a tile for each): a complete copy gets its own tile next to the streaming one.
///
/// A copy that is not complete never has a tile, and a streaming tile that played a copy goes back
/// to streaming (`stream` gives its Exe, StartDir and LaunchOptions by title). Copy tiles of games
/// Fit no longer keeps on the Deck are removed.
pub fn tiles(entries: &[crate::deck::Fields], home: &str, wants: &[TileWant], shared: bool, stream: &dyn Fn(&str) -> Option<Launch>) -> Tiles {
    use crate::deck::{MARKER as STREAM, appid as stream_appid};
    let is_stream = |fields: &crate::deck::Fields| text_field(fields, "DevkitGameID") == Some(STREAM);
    let streamed = |title: &str| entries.iter().any(|fields| is_stream(fields) && text_field(fields, "AppName") == Some(title));
    let mut out = Tiles::default();
    let mut next: Vec<crate::deck::Fields> = Vec::with_capacity(entries.len());
    for fields in entries {
        let mut fields = fields.clone();
        if text_field(&fields, "DevkitGameID") == Some(MARKER) {
            // Copy tiles are rebuilt below from what is wanted.
            continue;
        }
        if is_stream(&fields) {
            let title = text_field(&fields, "AppName").unwrap_or_default().to_owned();
            let id = stream_appid(&title);
            let local = if shared { wants.iter().find(|want| want.title == title).and_then(|want| want.launch.clone()) } else { None };
            if let Some(launch) = local {
                set_text(&mut fields, "Exe", &launch.exe);
                set_text(&mut fields, "StartDir", &launch.start);
                set_text(&mut fields, "LaunchOptions", &launch.args);
                out.proton_on.push(id);
            } else {
                if plays_a_copy(&fields, home)
                    && let Some(launch) = stream(&title)
                {
                    set_text(&mut fields, "Exe", &launch.exe);
                    set_text(&mut fields, "StartDir", &launch.start);
                    set_text(&mut fields, "LaunchOptions", &launch.args);
                }
                // A streaming tile runs Moonlight, which Proton would break.
                out.proton_off.push(id);
            }
        }
        next.push(fields);
    }
    for want in wants {
        let Some(launch) = &want.launch else { continue };
        if shared && streamed(&want.title) {
            continue;
        }
        let mut fields = shortcut(home, &want.game, &want.title, "", "", &launch.args, &want.collection);
        let id = appid(&launch.exe, &want.title);
        if let Some((_, node)) = fields.iter_mut().find(|(key, _)| key == "appid") {
            *node = crate::deck::Node::Int(id);
        }
        set_text(&mut fields, "Exe", &launch.exe);
        set_text(&mut fields, "StartDir", &launch.start);
        // Keep Steam's play time from the tile this one replaces.
        if let Some(old) = entries.iter().find(|old| text_field(old, "DevkitGameID") == Some(MARKER) && text_field(old, "Exe") == Some(launch.exe.as_str()))
            && let Some(time) = old.iter().find(|(key, _)| key.eq_ignore_ascii_case("LastPlayTime")).cloned()
            && let Some(slot) = fields.iter_mut().find(|(key, _)| key.eq_ignore_ascii_case("LastPlayTime"))
        {
            *slot = time;
        }
        out.proton_on.push(id);
        next.push(fields);
    }
    let unchanged = next.len() == entries.len() && next.iter().zip(entries).all(|(a, b)| a == b);
    if !unchanged {
        out.entries = Some(next);
    }
    out
}

/// Turns Proton off for a shortcut in the Deck's config.vdf. None when it was not set.
pub fn uncompat(config: &str, appid: u32) -> Option<String> {
    let lower = config.to_ascii_lowercase();
    let start = lower.find("\"compattoolmapping\"")?;
    let open = start + config[start..].find('{')?;
    // The end of the CompatToolMapping block, so a match outside it is never touched.
    let mut depth = 0usize;
    let mut close = None;
    for (index, ch) in config[open..].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    close = Some(open + index);
                    break;
                }
            }
            _ => {}
        }
    }
    let close = close?;
    let key = format!("\"{appid}\"");
    let at = open + config[open..close].find(&key)?;
    let body = at + config[at..close].find('{')?;
    let mut depth = 0usize;
    let mut end = None;
    for (index, ch) in config[body..close].char_indices() {
        match ch {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    end = Some(body + index + 1);
                    break;
                }
            }
            _ => {}
        }
    }
    let end = end?;
    // Take the line break and indent before the key too, so the file reads as before.
    let from = config[..at].trim_end_matches(['\t', ' ']).trim_end_matches(['\n', '\r']).len();
    Some(format!("{}{}", &config[..from], &config[end..]))
}

/// How a game's copy stands, as the window shows it.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct CopyState {
    /// `checking`, `synced`, `outdated`, `copying`, `waiting` (Deck offline or a game runs), `failed` or `missing` (gone from the PC).
    pub state: String,
    /// Bytes on the Deck once finished.
    pub total: u64,
    /// Bytes still to send, or sent so far while copying.
    pub pending: u64,
    pub done: u64,
    /// Free space on the Deck at the last check.
    pub free: u64,
    pub note: String,
}
