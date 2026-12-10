use crate::Text;
use crate::{
    Result,
    artwork::Kind,
    steps::{StepId, Tracker},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const MARKER: &str = "fit-steam-importer";
pub const FLATPAK: &str = "com.moonlight_stream.Moonlight";
const EXE: &str = "\"/usr/bin/flatpak\"";
pub const MOONLIGHT_CONF: &str = ".var/app/com.moonlight_stream.Moonlight/config/Moonlight Game Streaming Project/Moonlight.conf";
const BACKUP: &str = ".local/share/fit-steam-importer/backup";
pub const STEAM_COLLECTION: &str = "fit-pc-steam";
pub const LOCAL_COLLECTION: &str = "fit-pc-local";

#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Obj(Vec<(String, Node)>),
    Str(String),
    Int(u32),
}

pub type Fields = Vec<(String, Node)>;

fn text(bytes: &[u8], pos: &mut usize) -> Result<String> {
    let end = bytes[*pos..].iter().position(|byte| *byte == 0).ok_or("shortcuts.vdf is truncated.")?;
    let value = String::from_utf8_lossy(&bytes[*pos..*pos + end]).into_owned();
    *pos += end + 1;
    Ok(value)
}

fn object(bytes: &[u8], pos: &mut usize, depth: u8) -> Result<Fields> {
    if depth > 8 {
        return Err("shortcuts.vdf is nested too deeply.".into());
    }
    let mut fields = Vec::new();
    loop {
        let kind = *bytes.get(*pos).ok_or("shortcuts.vdf is truncated.")?;
        *pos += 1;
        if kind == 8 {
            return Ok(fields);
        }
        let key = text(bytes, pos)?;
        let node = match kind {
            0 => Node::Obj(object(bytes, pos, depth + 1)?),
            1 => Node::Str(text(bytes, pos)?),
            2 => {
                let raw = bytes.get(*pos..*pos + 4).ok_or("shortcuts.vdf is truncated.")?;
                *pos += 4;
                Node::Int(u32::from_le_bytes([raw[0], raw[1], raw[2], raw[3]]))
            }
            other => return Err(format!("shortcuts.vdf has an unknown field type {other}.").into()),
        };
        fields.push((key, node));
    }
}

pub fn parse_shortcuts(bytes: &[u8]) -> Result<Vec<Fields>> {
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let mut pos = 0;
    let root = object(bytes, &mut pos, 0)?;
    Ok(root.into_iter().find(|(key, _)| key.eq_ignore_ascii_case("shortcuts")).map_or_default(|(_, node)| match node {
        Node::Obj(list) => list
            .into_iter()
            .filter_map(|(_, entry)| match entry {
                Node::Obj(fields) => Some(fields),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }))
}

fn write_object(out: &mut Vec<u8>, fields: &[(String, Node)]) {
    for (key, node) in fields {
        match node {
            Node::Obj(children) => {
                out.push(0);
                out.extend(key.as_bytes());
                out.push(0);
                write_object(out, children);
                out.push(8);
            }
            Node::Str(value) => {
                out.push(1);
                out.extend(key.as_bytes());
                out.push(0);
                out.extend(value.as_bytes());
                out.push(0);
            }
            Node::Int(value) => {
                out.push(2);
                out.extend(key.as_bytes());
                out.push(0);
                out.extend(value.to_le_bytes());
            }
        }
    }
}

pub fn write_shortcuts(entries: &[Fields]) -> Vec<u8> {
    let list: Fields = entries.iter().enumerate().map(|(index, fields)| (index.to_string(), Node::Obj(fields.clone()))).collect();
    let mut out = Vec::new();
    write_object(&mut out, &[("shortcuts".into(), Node::Obj(list))]);
    out.push(8);
    out
}

fn field<'a>(fields: &'a [(String, Node)], name: &str) -> Option<&'a Node> {
    fields.iter().find(|(key, _)| key.eq_ignore_ascii_case(name)).map(|(_, node)| node)
}

pub fn owned(fields: &[(String, Node)]) -> bool {
    field(fields, "DevkitGameID") == Some(&Node::Str(MARKER.into()))
}

fn appid_of(fields: &[(String, Node)]) -> Option<u32> {
    match field(fields, "appid") {
        Some(Node::Int(id)) => Some(*id),
        _ => None,
    }
}

pub fn appid(title: &str) -> u32 {
    crc32fast::hash(format!("{EXE}{title}").as_bytes()) | 0x8000_0000
}

fn quoted(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stream {
    pub resolution: String,
    pub fps: String,
    pub bitrate: String,
}

pub fn launch_options(host: &str, title: &str, stream: &Stream) -> String {
    let mut options = format!("run {FLATPAK} stream {} {}", quoted(host), quoted(title));
    if !stream.resolution.is_empty() {
        options.push_str(&format!(" --resolution {}", stream.resolution));
    }
    if !stream.fps.is_empty() {
        options.push_str(&format!(" --fps {}", stream.fps));
    }
    if !stream.bitrate.is_empty() {
        options.push_str(&format!(" --bitrate {}", stream.bitrate));
    }
    options.push_str(" --quit-after");
    options
}

#[derive(Clone, Debug)]
pub struct Wanted {
    pub title: String,
    pub steam: bool,
    pub art: Vec<(Kind, Vec<u8>)>,
}

pub fn shortcut(wanted: &Wanted, host: &str, stream: &Stream, collection: &str) -> Fields {
    let str = |key: &str, value: &str| (key.to_owned(), Node::Str(value.to_owned()));
    let int = |key: &str, value: u32| (key.to_owned(), Node::Int(value));
    vec![
        int("appid", appid(&wanted.title)),
        str("AppName", &wanted.title),
        str("Exe", EXE),
        str("StartDir", "\"/usr/bin/\""),
        str("icon", ""),
        str("ShortcutPath", ""),
        str("LaunchOptions", &launch_options(host, &wanted.title, stream)),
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

#[derive(Debug, Default, PartialEq)]
pub struct Merge {
    pub entries: Vec<Fields>,
    pub added: usize,
    pub updated: usize,
    pub removed: Vec<u32>,
}

/// Fields Steam on the Deck maintains itself (it adds `sortas` and updates `LastPlayTime` when it rewrites shortcuts.vdf).
/// They are not Fit's to compare or overwrite, otherwise every shortcut looks changed after Steam touches the file.
const STEAM_FIELDS: [&str; 2] = ["LastPlayTime", "sortas"];

fn managed(fields: &[(String, Node)]) -> Vec<&(String, Node)> {
    fields.iter().filter(|(key, _)| !STEAM_FIELDS.iter().any(|steam| key.eq_ignore_ascii_case(steam))).collect()
}

fn keep_steam_fields(old: &[(String, Node)], mut fields: Fields) -> Fields {
    for steam in STEAM_FIELDS {
        let Some((key, value)) = old.iter().find(|(key, _)| key.eq_ignore_ascii_case(steam)) else { continue };
        match fields.iter_mut().find(|(field, _)| field.eq_ignore_ascii_case(steam)) {
            Some(slot) => slot.1 = value.clone(),
            None => fields.push((key.clone(), value.clone())),
        }
    }
    fields
}
pub fn merge(existing: Vec<Fields>, wanted: Vec<Fields>) -> Merge {
    let wanted_ids: Vec<u32> = wanted.iter().filter_map(|fields| appid_of(fields)).collect();
    let mut result = Merge::default();
    let mut previous = Vec::new();
    for fields in existing {
        if !owned(&fields) {
            result.entries.push(fields);
            continue;
        }
        match appid_of(&fields) {
            Some(id) if wanted_ids.contains(&id) => previous.push(fields),
            Some(id) => result.removed.push(id),
            None => {}
        }
    }
    for fields in wanted {
        let id = appid_of(&fields);
        if result.entries.iter().any(|kept| appid_of(kept) == id) {
            continue;
        }
        match previous.iter().find(|old| appid_of(old) == id) {
            None => {
                result.added += 1;
                result.entries.push(fields);
            }
            Some(old) if managed(old) == managed(&fields) => result.entries.push(old.clone()),
            Some(old) => {
                result.updated += 1;
                result.entries.push(keep_steam_fields(old, fields));
            }
        }
    }
    result
}

pub fn namespace_version(text: &str) -> u64 {
    serde_json::from_str::<Vec<Value>>(text).unwrap_or_default().iter().find(|item| item[0] == 1).and_then(|item| item[1].as_str().and_then(|value| value.parse().ok())).unwrap_or(0)
}

pub fn collections(text: &str, wanted: &[(&str, &str, Vec<u32>)], now: u64, floor: u64) -> Result<(String, u64)> {
    let mut list: Vec<Value> = if text.trim().is_empty() { Vec::new() } else { serde_json::from_str(text).map_err(|error| format!("The Deck's collections file is not valid JSON: {error}"))? };
    let version = list.iter().filter_map(|item| item[1]["version"].as_str().and_then(|value| value.parse::<u64>().ok())).max().unwrap_or(0).max(floor) + 1;
    for (id, name, apps) in wanted {
        let key = format!("user-collections.{id}");
        let entry = if apps.is_empty() {
            json!({"key": key, "timestamp": now, "is_deleted": true, "version": version.to_string()})
        } else {
            let value = json!({"id": id, "name": name, "added": apps, "removed": []}).to_string();
            json!({"key": key, "timestamp": now, "value": value, "version": version.to_string(), "conflictResolutionMethod": "custom", "strMethodId": "union-collections"})
        };
        match list.iter_mut().find(|item| item[0] == key.as_str()) {
            Some(item) => *item = json!([key, entry]),
            None => list.push(json!([key, entry])),
        }
    }
    Ok((serde_json::to_string(&list).text()?, version))
}

pub fn namespaces(text: &str, version: u64) -> String {
    let mut list: Vec<Value> = serde_json::from_str(text).unwrap_or_default();
    match list.iter_mut().find(|item| item[0] == 1) {
        Some(item) => *item = json!([1, version.to_string()]),
        None => list.push(json!([1, version.to_string()])),
    }
    serde_json::to_string(&list).unwrap_or_default()
}

pub fn moonlight_host(conf: &str) -> Option<String> {
    let mut section = "";
    let mut found = None;
    for line in conf.lines().map(str::trim) {
        if line.starts_with('[') {
            section = line;
            continue;
        }
        if section != "[hosts]" {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else { continue };
        if key.ends_with("\\hostname") && !value.trim().is_empty() && found.is_none() {
            found = Some(value.trim().trim_matches('"').to_owned());
        }
    }
    found
}

/// `[S]` keeps pgrep from matching the shell that runs this very line (its command line holds the
/// pattern too); without it the Deck always looked busy and Steam was never restarted.
pub const GAME_RUNNING: &str = "pgrep -f '[S]teamLaunch AppId=' >/dev/null && echo running || echo idle";

pub fn game_running(files: &dyn Files) -> Result<bool> {
    Ok(files.shell(GAME_RUNNING)?.trim() == "running")
}

pub trait Files {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>>;
    fn write(&self, path: &str, bytes: &[u8]) -> Result<()>;
    fn shell(&self, script: &str) -> Result<String>;
    /// Runs a script with `feed` writing its standard input as a stream, for data too big to hold in memory.
    fn stream(&self, _script: &str, _feed: &mut dyn FnMut(&mut dyn std::io::Write) -> Result<()>) -> Result<String> {
        Err("Copying games is not available on this connection.".into())
    }
}

pub fn sh(path: &str) -> String {
    format!("\"$HOME\"/'{}'", path.replace('\'', "'\\''"))
}

pub struct Ssh {
    pub target: String,
    pub connection: crate::deck_ssh::Connection,
}

impl Ssh {
    pub fn new(user: &str, host: &str) -> Result<Self> {
        Ok(Self::with(crate::deck_ssh::Connection::from_settings(user, host)?))
    }

    pub fn with(connection: crate::deck_ssh::Connection) -> Self {
        Self { target: connection.target(), connection }
    }

    fn call(&self, script: &str, input: &[u8]) -> Result<Vec<u8>> {
        self.connection.run(script, input)
    }
}
impl Files for Ssh {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        let output = self.call(&format!("f={}; if [ -f \"$f\" ]; then printf 1; cat \"$f\"; else printf 0; fi", sh(path)), &[])?;
        Ok(match output.split_first() {
            Some((b'1', rest)) => Some(rest.to_vec()),
            _ => None,
        })
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Result<()> {
        self.call(&format!("f={}; mkdir -p \"$(dirname \"$f\")\" && {{ cat > \"$f.fit-tmp\" && mv \"$f.fit-tmp\" \"$f\"; }} || {{ rm -f \"$f.fit-tmp\"; exit 1; }}", sh(path)), bytes).map(|_| ())
    }

    fn shell(&self, script: &str) -> Result<String> {
        self.call(script, &[]).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }

    fn stream(&self, script: &str, feed: &mut dyn FnMut(&mut dyn std::io::Write) -> Result<()>) -> Result<String> {
        self.connection.stream(script, feed).map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
    }
}

#[derive(Clone, Debug, Default)]
pub struct Config {
    pub moonlight_host: String,
    pub stream: Stream,
    pub steam_collection: String,
    pub local_collection: String,
    pub kind_collections: bool,
    pub extra: Vec<(String, String, Vec<String>)>,
    pub removed: Vec<String>,
    /// Streaming tiles that play a complete copy instead (one tile per game), by title.
    pub local: BTreeMap<String, crate::deck_copy::Launch>,
}

#[derive(Debug, Default, PartialEq)]
pub struct Report {
    pub user: String,
    pub host: String,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
    pub artwork: usize,
}

pub fn user_id(files: &dyn Files) -> Result<String> {
    let found = files.shell("ls -t \"$HOME\"/.local/share/Steam/userdata/*/config/localconfig.vdf 2>/dev/null | head -1")?;
    found
        .trim()
        .split("/userdata/")
        .nth(1)
        .and_then(|rest| rest.split('/').next())
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_ascii_digit()) && *id != "0")
        .map(str::to_owned)
        .ok_or_else(|| "No signed-in Steam account was found on the Deck.".into())
}

pub fn host(files: &dyn Files, config: &Config) -> Result<String> {
    if !config.moonlight_host.trim().is_empty() {
        return Ok(config.moonlight_host.trim().to_owned());
    }
    let conf = files.read(MOONLIGHT_CONF)?.ok_or("Moonlight is not set up on the Deck. Install it from Discover and pair it with this PC.")?;
    moonlight_host(&String::from_utf8_lossy(&conf)).ok_or_else(|| "Moonlight on the Deck has no paired PC yet.".into())
}

pub fn names(entries: &[Fields], ids: &[u32]) -> Vec<String> {
    ids.iter()
        .filter_map(|id| {
            entries.iter().find(|fields| appid_of(fields) == Some(*id)).and_then(|fields| fields.iter().find(|(key, _)| key == "AppName")).and_then(|(_, node)| match node {
                Node::Str(name) => Some(name.clone()),
                _ => None,
            })
        })
        .collect()
}

fn describe_plan(tracker: &mut Tracker, existing: &[Fields], wanted: &[Fields], merged: &Merge) {
    let mut added = Vec::new();
    let mut updated = Vec::new();
    for fields in wanted {
        let Some(id) = appid_of(fields) else { continue };
        if !merged.entries.iter().any(|kept| kept == fields) {
            continue;
        }
        match existing.iter().find(|old| owned(old) && appid_of(old) == Some(id)) {
            None => added.push(id),
            Some(old) if old != fields => updated.push(id),
            Some(_) => {}
        }
    }
    for (label, list) in [("Add", names(wanted, &added)), ("Update", names(wanted, &updated)), ("Remove", names(existing, &merged.removed))] {
        if !list.is_empty() {
            tracker.detail(format!("{label}: {}", list.join(", ")));
        }
    }
}

fn describe_state(tracker: &mut Tracker, user: &str, existing: &[Fields]) {
    tracker.detail(format!("Steam user ID: {user}"));
    tracker.detail(format!("Existing shortcuts: {} ({} from Fit)", existing.len(), existing.iter().filter(|fields| owned(fields)).count()));
    tracker.done(format!("Steam account {user} · {} shortcuts", existing.len()));
}

pub fn connect(tracker: &mut Tracker, deck: &dyn crate::system::Deck, user: &str, address: &str) -> Result<Box<dyn Files + Send>> {
    let source = match crate::settings::current().deck_auth {
        crate::settings::DeckAuth::Password => "password",
        crate::settings::DeckAuth::Key => "Fit's own key",
        crate::settings::DeckAuth::Agent => "key from SSH agent",
    };
    let target = format!("{user}@{address} · {source}");
    tracker.begin(StepId::Connect, target.clone())?;
    tracker.detail(format!("Host: {user}@{address}"));
    tracker.detail(format!("Sign-in: {source}"));
    let files = deck.connect(user, address)?;
    files.shell("true")?;
    tracker.done(target);
    Ok(files)
}

pub fn test_connection(files: &dyn Files, config: &Config, tracker: &mut Tracker) -> Result<String> {
    tracker.begin(StepId::Read, "")?;
    let user = user_id(files)?;
    let existing = files.read(&format!(".local/share/Steam/userdata/{user}/config/shortcuts.vdf"))?.map_or(Ok(Vec::new()), |bytes| parse_shortcuts(&bytes))?;
    let host = host(files, config)?;
    tracker.detail(format!("Moonlight streams from: {host}"));
    describe_state(tracker, &user, &existing);
    Ok(format!("Connected · Steam account {user} · Moonlight streams from {host}"))
}

pub fn verify(files: &dyn Files, wanted: &[Wanted], report: &Report, tracker: &mut Tracker) -> Result<()> {
    tracker.begin(StepId::Verify, "")?;
    let bytes = files.read(&format!(".local/share/Steam/userdata/{}/config/shortcuts.vdf", report.user))?.unwrap_or_default();
    let entries = parse_shortcuts(&bytes)?;
    let mut expected: Vec<u32> = wanted.iter().map(|item| appid(&item.title)).collect();
    expected.sort_unstable();
    expected.dedup();
    let ours = entries.iter().filter(|fields| owned(fields)).count();
    let found = entries.iter().filter(|fields| owned(fields) && appid_of(fields).is_some_and(|id| expected.contains(&id))).count();
    tracker.detail(format!("Fit shortcuts on the Deck: {found} of {}", expected.len()));
    tracker.detail(format!("Shortcuts in total: {}", entries.len()));
    if found != expected.len() || ours != found {
        return Err(format!("Verification found {found} of {} Fit shortcuts and {} left over on the Deck.", expected.len(), ours - found).into());
    }
    tracker.done(format!("{found} Fit shortcuts confirmed"));
    Ok(())
}

fn shortcuts_for(wanted: &[Wanted], host: &str, config: &Config) -> Vec<Fields> {
    wanted
        .iter()
        .map(|item| {
            let mut fields = shortcut(item, host, &config.stream, if item.steam { &config.steam_collection } else { &config.local_collection });
            if let Some(launch) = config.local.get(&item.title) {
                for (name, value) in [("Exe", &launch.exe), ("StartDir", &launch.start), ("LaunchOptions", &launch.args)] {
                    if let Some((_, node)) = fields.iter_mut().find(|(key, _)| key == name) {
                        *node = Node::Str(value.clone());
                    }
                }
            }
            fields
        })
        .collect()
}

pub fn preview(files: &dyn Files, wanted: &[Wanted], config: &Config) -> Result<Report> {
    preview_tracked(files, wanted, config, &mut Tracker::silent())
}

pub fn preview_tracked(files: &dyn Files, wanted: &[Wanted], config: &Config, tracker: &mut Tracker) -> Result<Report> {
    tracker.begin(StepId::Read, "")?;
    let user = user_id(files)?;
    let host = if wanted.is_empty() { String::new() } else { host(files, config)? };
    let original = files.read(&format!(".local/share/Steam/userdata/{user}/config/shortcuts.vdf"))?.unwrap_or_default();
    let shortcuts = shortcuts_for(wanted, &host, config);
    let existing = parse_shortcuts(&original)?;
    describe_state(tracker, &user, &existing);
    tracker.begin(StepId::Plan, "")?;
    let merged = merge(existing.clone(), shortcuts.clone());
    describe_plan(tracker, &existing, &shortcuts, &merged);
    tracker.done(format!("{} to add, {} to update, {} to remove", merged.added, merged.updated, merged.removed.len()));
    let artwork = wanted.iter().map(|item| item.art.len()).sum();
    Ok(Report { user, host, added: merged.added, updated: merged.updated, removed: merged.removed.len(), artwork })
}

fn sha256_hex(bytes: &[u8]) -> String {
    use sha2::{Digest, Sha256};
    use std::fmt::Write as _;
    Sha256::digest(bytes).iter().fold(String::with_capacity(64), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// Reads `sha256sum` lines (`hash  name`) for files in the grid folder, whose names are plain.
fn grid_hashes(text: &str) -> BTreeMap<&str, String> {
    text.lines().filter_map(|line| line.split_once("  ")).filter(|(hash, _)| hash.len() == 64).map(|(hash, name)| (name, hash.to_owned())).collect()
}

pub fn sync(files: &dyn Files, wanted: &[Wanted], config: &Config, now: u64) -> Result<Report> {
    sync_tracked(files, wanted, config, now, &mut Tracker::silent())
}

pub fn sync_tracked(files: &dyn Files, wanted: &[Wanted], config: &Config, now: u64, tracker: &mut Tracker) -> Result<Report> {
    tracker.begin(StepId::Read, "")?;
    let user = user_id(files)?;
    let host = if wanted.is_empty() { String::new() } else { host(files, config)? };
    let base = format!(".local/share/Steam/userdata/{user}/config");
    let shortcuts_path = format!("{base}/shortcuts.vdf");
    let collections_path = format!("{base}/cloudstorage/cloud-storage-namespace-1.json");
    let namespaces_path = format!("{base}/cloudstorage/cloud-storage-namespaces.json");
    let original = files.read(&shortcuts_path)?.unwrap_or_default();
    let collections_text = files.read(&collections_path)?.unwrap_or_default();
    let namespaces_text = files.read(&namespaces_path)?.unwrap_or_default();
    for (name, bytes) in [("shortcuts.vdf", &original), ("cloud-storage-namespace-1.json", &collections_text), ("cloud-storage-namespaces.json", &namespaces_text)] {
        if !bytes.is_empty() {
            files.write(&format!("{BACKUP}/{name}"), bytes)?;
            tracker.detail(format!("Backed up {name}"));
        }
    }
    let shortcuts = shortcuts_for(wanted, &host, config);
    let existing = parse_shortcuts(&original)?;
    describe_state(tracker, &user, &existing);
    tracker.begin(StepId::Plan, "")?;
    let merged = merge(existing.clone(), shortcuts.clone());
    describe_plan(tracker, &existing, &shortcuts, &merged);
    tracker.done(format!("{} to add, {} to update, {} to remove", merged.added, merged.updated, merged.removed.len()));
    let total: usize = wanted.iter().map(|item| item.art.len()).sum();
    tracker.begin(StepId::Artwork, format!("0/{total}"))?;
    let mut planned = Vec::with_capacity(total);
    for item in wanted {
        let id = appid(&item.title);
        for (kind, bytes) in &item.art {
            planned.push((crate::artwork::file_name(id, *kind, crate::artwork::extension(bytes)?), bytes, &item.title));
        }
    }
    // One sha256sum on the Deck tells which covers are already there as they are; only the rest go over.
    let names: Vec<&str> = planned.iter().map(|(name, _, _)| name.as_str()).collect();
    let listing = if names.is_empty() { String::new() } else { files.shell(&format!("cd {}/grid 2>/dev/null && sha256sum -- {} 2>/dev/null; true", sh(&base), names.join(" ")))? };
    let on_deck = grid_hashes(&listing);
    let mut artwork = 0;
    let mut kept = 0;
    let mut sent = 0u64;
    for (name, bytes, title) in planned {
        tracker.checkpoint()?;
        artwork += 1;
        if on_deck.get(name.as_str()) == Some(&sha256_hex(bytes)) {
            kept += 1;
            continue;
        }
        files.write(&format!("{base}/grid/{name}"), bytes)?;
        sent += bytes.len() as u64;
        tracker.progress(artwork, total, sent, format!("{artwork}/{total} · {} · {title}", crate::steps::bytes(sent)));
    }
    if kept > 0 {
        tracker.detail(format!("{kept} of {total} already on the Deck as they are, not sent again"));
    }
    if !merged.removed.is_empty() {
        let names: Vec<String> = merged.removed.iter().map(|id| format!("{}/grid/{id}", sh(&base))).collect();
        files.shell(&format!("for f in {}; do rm -f \"$f\"p.* \"$f\".* \"$f\"_hero.* \"$f\"_logo.* \"$f\"_icon.*; done", names.join(" ")))?;
        tracker.detail(format!("Removed the artwork of {} old shortcut(s)", merged.removed.len()));
    }
    tracker.done(format!("{artwork}/{total} files · {} sent · {kept} unchanged", crate::steps::bytes(sent)));
    tracker.begin(StepId::Shortcuts, "")?;
    tracker.commit();
    let written = write_shortcuts(&merged.entries);
    files.write(&shortcuts_path, &written)?;
    tracker.done(format!("{} shortcuts · {}", merged.entries.len(), crate::steps::bytes(written.len() as u64)));
    tracker.begin(StepId::Collections, "")?;
    let ids = |steam: bool| if config.kind_collections { wanted.iter().filter(|item| item.steam == steam).map(|item| appid(&item.title)).collect::<Vec<_>>() } else { Vec::new() };
    let mut lists: Vec<(&str, &str, Vec<u32>)> = vec![(STEAM_COLLECTION, &config.steam_collection, ids(true)), (LOCAL_COLLECTION, &config.local_collection, ids(false))];
    for (id, name, titles) in &config.extra {
        lists.push((id, name, titles.iter().filter(|title| wanted.iter().any(|item| &item.title == *title)).map(|title| appid(title)).collect()));
    }
    for id in &config.removed {
        lists.push((id, "", Vec::new()));
    }
    let (collections_json, version) = collections(&String::from_utf8_lossy(&collections_text), &lists, now, namespace_version(&String::from_utf8_lossy(&namespaces_text)))?;
    files.write(&collections_path, collections_json.as_bytes())?;
    files.write(&namespaces_path, namespaces(&String::from_utf8_lossy(&namespaces_text), version).as_bytes())?;
    for (_, name, apps) in &lists {
        if !name.is_empty() {
            tracker.detail(format!("{name}: {} game(s)", apps.len()));
        }
    }
    tracker.done(format!("{} collection(s) · version {version}", lists.len()));
    tracker.begin(StepId::Restart, "")?;
    if game_running(files)? {
        tracker.done("A game is running on the Deck, so Steam was left open; the changes show after Steam restarts");
    } else {
        files.shell("pkill -KILL -x steam || true")?;
        tracker.done("Steam closed; Game Mode starts it again");
    }
    Ok(Report { user, host, added: merged.added, updated: merged.updated, removed: merged.removed.len(), artwork })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::BTreeMap};

    #[derive(Default)]
    struct Fake {
        files: RefCell<BTreeMap<String, Vec<u8>>>,
        commands: RefCell<Vec<String>>,
        game: std::cell::Cell<bool>,
    }

    impl Files for Fake {
        fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
            Ok(self.files.borrow().get(path).cloned())
        }
        fn write(&self, path: &str, bytes: &[u8]) -> Result<()> {
            self.commands.borrow_mut().push(format!("write {path}"));
            self.files.borrow_mut().insert(path.into(), bytes.to_vec());
            Ok(())
        }
        fn shell(&self, script: &str) -> Result<String> {
            self.commands.borrow_mut().push(script.into());
            if script == GAME_RUNNING && self.game.get() {
                return Ok("running".into());
            }
            if let Some(names) = script.split_once("sha256sum -- ").map(|(_, rest)| rest.split(" 2>").next().unwrap_or_default()) {
                let files = self.files.borrow();
                return Ok(names
                    .split(' ')
                    .filter_map(|name| files.iter().find(|(path, _)| path.ends_with(&format!("/grid/{name}"))).map(|(_, bytes)| format!("{}  {name}\n", sha256_hex(bytes))))
                    .collect());
            }
            Ok(if script.starts_with("ls -t") { "/home/deck/.local/share/Steam/userdata/4242/config/localconfig.vdf\n".into() } else { String::new() })
        }
    }

    fn user_shortcut() -> Fields {
        vec![
            ("appid".into(), Node::Int(0x8000_0001)),
            ("AppName".into(), Node::Str("Emulator".into())),
            ("Exe".into(), Node::Str("/usr/bin/emu".into())),
            ("tags".into(), Node::Obj(vec![("0".into(), Node::Str("Mine".into()))])),
        ]
    }

    fn png() -> Vec<u8> {
        let mut bytes = Vec::new();
        image::DynamicImage::ImageRgb8(image::RgbImage::new(4, 4)).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        bytes
    }

    fn wanted(title: &str, steam: bool) -> Wanted {
        Wanted { title: title.into(), steam, art: vec![(Kind::Capsule, png())] }
    }

    fn config() -> Config {
        Config { steam_collection: "PC · Steam".into(), local_collection: "PC · Non-Steam".into(), kind_collections: true, ..Config::default() }
    }

    #[test]
    fn vdf_round_trips_and_ids_are_stable() {
        let entries = vec![user_shortcut(), shortcut(&wanted("Hades", true), "PC", &Stream::default(), "PC · Steam")];
        assert_eq!(parse_shortcuts(&write_shortcuts(&entries)).unwrap(), entries);
        assert_eq!(appid("Hades"), appid("Hades"));
        assert_ne!(appid("Hades"), appid("Hades II"));
        assert!(appid("Hades") & 0x8000_0000 != 0);
        assert!(parse_shortcuts(b"\0shortcuts\0\x01").is_err());
        assert!(parse_shortcuts(&[]).unwrap().is_empty());
    }

    #[test]
    fn launch_options_quote_titles_and_add_flags() {
        let plain = launch_options("GAMING-PC", "Assassin's \"Creed\"", &Stream::default());
        assert_eq!(plain, "run com.moonlight_stream.Moonlight stream \"GAMING-PC\" \"Assassin's \\\"Creed\\\"\" --quit-after");
        let tuned = launch_options("PC", "Hades", &Stream { resolution: "1280x800".into(), fps: "60".into(), bitrate: "20000".into() });
        assert!(tuned.ends_with("--resolution 1280x800 --fps 60 --bitrate 20000 --quit-after"));
    }

    #[test]
    fn fields_steam_maintains_do_not_count_as_changes() {
        let stream = Stream::default();
        let fresh = vec![shortcut(&wanted("Hades", false), "PC", &stream, "PC · Non-Steam")];
        let mut on_deck = fresh[0].clone();
        on_deck.insert(on_deck.len() - 1, ("sortas".into(), Node::Str(String::new())));
        if let Some(slot) = on_deck.iter_mut().find(|(key, _)| key == "LastPlayTime") {
            slot.1 = Node::Int(1_700_000_000);
        }
        let merged = merge(vec![on_deck.clone()], fresh.clone());
        assert_eq!((merged.added, merged.updated, merged.removed.len()), (0, 0, 0));
        assert_eq!(merged.entries, vec![on_deck.clone()], "Steam's own fields are kept as they are");
        let mut renamed_host = vec![shortcut(&wanted("Hades", false), "Other PC", &stream, "PC · Non-Steam")];
        let merged = merge(vec![on_deck], std::mem::take(&mut renamed_host));
        assert_eq!(merged.updated, 1);
        assert!(merged.entries[0].iter().any(|(key, value)| key == "LastPlayTime" && *value == Node::Int(1_700_000_000)), "play time survives an update");
    }

    #[test]
    fn a_sync_followed_by_a_plan_has_nothing_to_do_even_after_steam_rewrites_the_file() {
        let fake = Fake::default();
        let base = ".local/share/Steam/userdata/4242/config";
        fake.write(MOONLIGHT_CONF, b"[hosts]\n1\\hostname=GAMING-PC\n").unwrap();
        fake.write(&format!("{base}/shortcuts.vdf"), &write_shortcuts(&[user_shortcut()])).unwrap();
        let games = [wanted("Hades", true), wanted("Stellar Blade", false)];
        sync(&fake, &games, &config(), 7).unwrap();
        let plan = preview(&fake, &games, &config()).unwrap();
        assert_eq!((plan.added, plan.updated, plan.removed), (0, 0, 0), "right after a sync");
        let path = format!("{base}/shortcuts.vdf");
        let mut entries = parse_shortcuts(&fake.files.borrow()[&path]).unwrap();
        for entry in &mut entries {
            entry.insert(entry.len() - 1, ("sortas".into(), Node::Str(String::new())));
            if let Some(slot) = entry.iter_mut().find(|(key, _)| key == "LastPlayTime") {
                slot.1 = Node::Int(1_796_000_000);
            }
        }
        fake.write(&path, &write_shortcuts(&entries)).unwrap();
        let plan = preview(&fake, &games, &config()).unwrap();
        assert_eq!((plan.added, plan.updated, plan.removed), (0, 0, 0), "after Steam on the Deck rewrote shortcuts.vdf");
    }

    #[test]
    fn merge_only_touches_owned_entries() {
        let old_one = shortcut(&wanted("Old", false), "PC", &Stream::default(), "x");
        let kept = shortcut(&wanted("Hades", true), "PC", &Stream::default(), "PC · Steam");
        let result = merge(
            vec![user_shortcut(), old_one, kept.clone()],
            vec![shortcut(&wanted("Hades", true), "NEWPC", &Stream::default(), "PC · Steam"), shortcut(&wanted("Stellar Blade", false), "NEWPC", &Stream::default(), "PC · Non-Steam")],
        );
        assert_eq!((result.added, result.updated, result.removed.clone()), (1, 1, vec![appid("Old")]));
        assert_eq!(result.entries[0], user_shortcut());
        assert_eq!(result.entries.len(), 3);
        assert!(!owned(&user_shortcut()) && owned(&kept));
        let again = merge(result.entries.clone(), result.entries[1..].to_vec());
        assert_eq!((again.added, again.updated, again.removed.len()), (0, 0, 0));
    }

    #[test]
    fn collections_keep_user_collections_and_bump_versions() {
        let existing = r#"[["user-collections.uc-abc",{"key":"user-collections.uc-abc","timestamp":1,"value":"{\"id\":\"uc-abc\",\"name\":\"Favourites 2\",\"added\":[10],\"removed\":[]}","version":"41"}],["showcases",{"key":"showcases","version":"7"}]]"#;
        let (text, version) = collections(existing, &[(STEAM_COLLECTION, "PC · Steam", vec![appid("Hades")]), (LOCAL_COLLECTION, "PC · Non-Steam", vec![])], 99, 3).unwrap();
        assert_eq!(version, 42);
        let list: Vec<Value> = serde_json::from_str(&text).unwrap();
        assert_eq!(list.len(), 4);
        assert_eq!(list[0][0], "user-collections.uc-abc");
        let ours: Value = serde_json::from_str(list[2][1]["value"].as_str().unwrap()).unwrap();
        assert_eq!((ours["name"].as_str(), ours["added"][0].as_u64()), (Some("PC · Steam"), Some(u64::from(appid("Hades")))));
        assert_eq!(list[3][1]["is_deleted"], true);
        assert_eq!(namespaces(r#"[[1,"41"],[3,"2"]]"#, 42), r#"[[1,"42"],[3,"2"]]"#);
        assert!(collections("not json", &[], 1, 0).is_err());
        assert_eq!(namespace_version(r#"[[1,"41"]]"#), 41);
    }

    #[test]
    fn moonlight_host_comes_from_the_paired_pc() {
        let conf = "[general]\nhostname=nope\n[hosts]\n1\\hostname=GAMING-PC\n1\\localaddress=192.168.1.20\n2\\hostname=Other\nsize=2\n";
        assert_eq!(moonlight_host(conf).as_deref(), Some("GAMING-PC"));
        assert_eq!(moonlight_host("[hosts]\nsize=0\n"), None);
    }

    #[test]
    fn covers_already_on_the_deck_are_not_sent_again() {
        let fake = Fake::default();
        let base = ".local/share/Steam/userdata/4242/config";
        fake.write(MOONLIGHT_CONF, b"[hosts]\n1\\hostname=GAMING-PC\n").unwrap();
        let games = [wanted("Hades", true), wanted("Stellar Blade", false)];
        sync(&fake, &games, &config(), 7).unwrap();
        let grid_writes = |fake: &Fake| fake.commands.borrow().iter().filter(|command| command.starts_with("write ") && command.contains("/grid/")).count();
        assert_eq!(grid_writes(&fake), 2);
        fake.commands.borrow_mut().clear();
        let report = sync(&fake, &games, &config(), 8).unwrap();
        assert_eq!((grid_writes(&fake), report.artwork), (0, 2), "nothing changed, so no cover is sent");
        // A cover changed on the Deck (or on the PC) is sent again.
        fake.files.borrow_mut().insert(format!("{base}/grid/{}p.png", appid("Hades")), b"old".to_vec());
        fake.commands.borrow_mut().clear();
        sync(&fake, &games, &config(), 9).unwrap();
        assert_eq!(grid_writes(&fake), 1);
    }

    #[test]
    fn sync_writes_shortcuts_grid_collections_and_backs_up() {
        let fake = Fake::default();
        let base = ".local/share/Steam/userdata/4242/config";
        fake.write(MOONLIGHT_CONF, b"[hosts]\n1\\hostname=GAMING-PC\n").unwrap();
        fake.write(&format!("{base}/shortcuts.vdf"), &write_shortcuts(&[user_shortcut()])).unwrap();
        fake.write(&format!("{base}/cloudstorage/cloud-storage-namespaces.json"), br#"[[1,"5"]]"#).unwrap();
        let report = sync(&fake, &[wanted("Hades", true), wanted("Stellar Blade", false)], &config(), 7).unwrap();
        assert_eq!((report.user.as_str(), report.host.as_str(), report.added, report.artwork), ("4242", "GAMING-PC", 2, 2));
        let files = fake.files.borrow();
        let shortcuts = parse_shortcuts(&files[&format!("{base}/shortcuts.vdf")]).unwrap();
        assert_eq!(shortcuts.len(), 3);
        assert!(files.contains_key(&format!("{base}/grid/{}p.png", appid("Hades"))));
        assert!(files.contains_key(&format!("{BACKUP}/shortcuts.vdf")));
        assert_eq!(files[&format!("{base}/cloudstorage/cloud-storage-namespaces.json")], br#"[[1,"6"]]"#.to_vec());
        drop(files);
        assert!(fake.commands.borrow().iter().any(|command| command.contains("pkill -KILL -x steam")));
        let extra = Config { extra: vec![("fit-c-shooters".into(), "Shooters".into(), vec!["Hades".into(), "Missing".into()])], removed: vec!["fit-c-old".into()], ..config() };
        sync(&fake, &[wanted("Hades", true), wanted("Stellar Blade", false)], &extra, 9).unwrap();
        let text = String::from_utf8(fake.files.borrow()[&format!("{base}/cloudstorage/cloud-storage-namespace-1.json")].clone()).unwrap();
        let list: Vec<Value> = serde_json::from_str(&text).unwrap();
        let shooters: Value = serde_json::from_str(list.iter().find(|item| item[0] == "user-collections.fit-c-shooters").unwrap()[1]["value"].as_str().unwrap()).unwrap();
        assert_eq!(shooters["added"], json!([appid("Hades")]));
        assert_eq!(list.iter().find(|item| item[0] == "user-collections.fit-c-old").unwrap()[1]["is_deleted"], true);
        let removed = sync(&fake, &[], &config(), 8).unwrap();
        assert_eq!(removed.removed, 2);
        assert_eq!(parse_shortcuts(&fake.files.borrow()[&format!("{base}/shortcuts.vdf")]).unwrap(), vec![user_shortcut()]);
        assert!(fake.commands.borrow().iter().any(|command| command.contains("rm -f")));
    }

    #[test]
    fn steam_on_the_deck_is_not_restarted_while_a_game_runs() {
        let fake = Fake::default();
        let base = ".local/share/Steam/userdata/4242/config";
        fake.write(
            MOONLIGHT_CONF,
            br"[hosts]
1\hostname=GAMING-PC
",
        )
        .unwrap();
        fake.write(&format!("{base}/shortcuts.vdf"), &write_shortcuts(&[user_shortcut()])).unwrap();
        fake.game.set(true);
        sync(&fake, &[wanted("Hades", true)], &config(), 7).unwrap();
        assert!(fake.files.borrow().contains_key(&format!("{base}/shortcuts.vdf")));
        assert!(fake.commands.borrow().iter().any(|command| command == GAME_RUNNING));
        assert!(!fake.commands.borrow().iter().any(|command| command.contains("pkill")));
        fake.game.set(false);
        sync(&fake, &[wanted("Hades", true)], &config(), 8).unwrap();
        assert!(fake.commands.borrow().iter().any(|command| command.contains("pkill -KILL -x steam")));
    }
}
