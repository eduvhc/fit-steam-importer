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
use std::{
    collections::BTreeMap,
    io::{Read, Write},
    path::Path,
};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub size: u64,
    pub mtime: i64,
}

impl Entry {
    fn same(self, other: Entry) -> bool {
        self.size == other.size && (self.mtime - other.mtime).abs() <= 2
    }
}

pub type Manifest = BTreeMap<String, Entry>;

/// The folder name a game gets on the Deck: its PC folder name, made safe for a path.
pub fn folder_name(folder: &Path) -> Result<String> {
    let name: String = folder.file_name().map_or_default(|name| name.to_string_lossy().into_owned()).chars().map(|c| if c == '/' || c == '\\' || c.is_control() { '_' } else { c }).collect();
    let name = name.trim().to_owned();
    if name.is_empty() || name == "." || name == ".." {
        return Err("This game has no folder that can be copied.".into());
    }
    Ok(name)
}

/// Every file in a game folder, by its path with forward slashes. Links are skipped.
pub fn local(dir: &Path) -> Result<Manifest> {
    let mut manifest = Manifest::new();
    for item in walkdir::WalkDir::new(dir).follow_links(false) {
        let item = item.map_err(|error| format!("Fit could not read {}: {error}", dir.display()))?;
        if !item.file_type().is_file() {
            continue;
        }
        let meta = item.metadata().map_err(|error| format!("Fit could not read {}: {error}", item.path().display()))?;
        let rel = item.path().strip_prefix(dir).text()?.to_string_lossy().replace('\\', "/");
        if rel.ends_with(PART) {
            continue;
        }
        manifest.insert(rel, Entry { size: meta.len(), mtime: mtime(&meta) });
    }
    Ok(manifest)
}

fn mtime(meta: &std::fs::Metadata) -> i64 {
    meta.modified().ok().and_then(|time| time.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |since| i64::try_from(since.as_secs()).unwrap_or(0))
}

/// What the Deck holds for one game: finished files and the parts of unfinished big ones.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Remote {
    pub files: Manifest,
    pub parts: BTreeMap<String, u64>,
}

impl Remote {
    pub fn bytes(&self) -> u64 {
        self.files.values().map(|entry| entry.size).sum::<u64>() + self.parts.values().sum::<u64>()
    }
}

/// Reads the Deck's listing (`path NUL size NUL time NUL` per file, paths below [`ROOT`]) into one entry per game folder.
pub fn parse_listing(bytes: &[u8]) -> BTreeMap<String, Remote> {
    let mut games: BTreeMap<String, Remote> = BTreeMap::new();
    let fields: Vec<&[u8]> = bytes.split(|byte| *byte == 0).collect();
    for record in fields.as_chunks::<3>().0 {
        let path = String::from_utf8_lossy(record[0]).into_owned();
        let (Some(size), Some(time)) =
            (std::str::from_utf8(record[1]).ok().and_then(|text| text.trim().parse::<u64>().ok()), std::str::from_utf8(record[2]).ok().and_then(|text| text.trim().parse::<f64>().ok()))
        else {
            continue;
        };
        let Some((game, rel)) = path.split_once('/') else { continue };
        let remote = games.entry(game.to_owned()).or_default();
        match rel.strip_suffix(PART) {
            Some(base) => {
                remote.parts.insert(base.to_owned(), size);
            }
            None => {
                remote.files.insert(rel.to_owned(), Entry { size, mtime: time as i64 });
            }
        }
    }
    games
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plan {
    /// Small files to send in one stream.
    pub small: Vec<String>,
    /// Big files to send one by one, with the offset to resume from.
    pub big: Vec<(String, u64)>,
    /// Files and parts on the Deck the PC no longer has.
    pub delete: Vec<String>,
    /// Bytes still to send.
    pub to_send: u64,
    /// Bytes the copy takes once finished.
    pub total: u64,
    /// More bytes the Deck needs than it holds for this game now.
    pub grows: u64,
}

impl Plan {
    pub fn done(&self) -> bool {
        self.small.is_empty() && self.big.is_empty() && self.delete.is_empty()
    }
}

pub fn plan(local: &Manifest, remote: &Remote) -> Plan {
    let mut plan = Plan { total: local.values().map(|entry| entry.size).sum(), ..Plan::default() };
    for (rel, entry) in local {
        if remote.files.get(rel).is_some_and(|there| there.same(*entry)) {
            continue;
        }
        if entry.size >= BIG {
            let part = remote.parts.get(rel).copied().unwrap_or(0);
            let offset = if part <= entry.size { part.saturating_sub(RESUME_MARGIN) } else { 0 };
            plan.to_send += entry.size - offset;
            plan.big.push((rel.clone(), offset));
        } else {
            plan.to_send += entry.size;
            plan.small.push(rel.clone());
        }
    }
    plan.delete = remote.files.keys().filter(|rel| !local.contains_key(*rel)).cloned().collect();
    plan.delete.extend(remote.parts.keys().filter(|rel| !plan.big.iter().any(|(big, _)| big == *rel)).map(|rel| format!("{rel}{PART}")));
    plan.grows = plan.total.saturating_sub(remote.bytes());
    plan
}

/// Refuses a copy the Deck has no room for, keeping [`SLACK`] free.
pub fn check_space(plan: &Plan, free: u64, title: &str) -> Result<()> {
    if plan.grows + SLACK > free {
        return Err(format!(
            "Not enough space on the Deck for {title}. It needs {} more and has {} free (Fit keeps {} spare).",
            crate::steps::bytes(plan.grows),
            crate::steps::bytes(free),
            crate::steps::bytes(SLACK)
        )
        .into());
    }
    Ok(())
}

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

/// SHA-256 by path, worked out on the PC while the files were sent.
pub type Hashes = BTreeMap<String, String>;

/// Reads through and keeps the SHA-256 of what passed.
struct Hashing<R> {
    inner: R,
    hasher: sha2::Sha256,
}

impl<R: Read> Read for Hashing<R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        use sha2::Digest;
        let read = self.inner.read(buffer)?;
        self.hasher.update(&buffer[..read]);
        Ok(read)
    }
}

impl<R> Hashing<R> {
    fn new(inner: R) -> Self {
        use sha2::Digest;
        Self { inner, hasher: sha2::Sha256::new() }
    }
    fn hex(self) -> String {
        use sha2::Digest;
        hex(&self.hasher.finalize())
    }
}

fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    bytes.iter().fold(String::with_capacity(bytes.len() * 2), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// SHA-256 of a file on the PC.
pub fn hash_file(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = std::fs::File::open(path).map_err(|error| format!("Fit could not read {}: {error}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buffer = vec![0u8; CHUNK];
    loop {
        let read = file.read(&mut buffer).map_err(|error| format!("Fit could not read {}: {error}", path.display()))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(hex(&hasher.finalize()))
}

/// Compares files on the Deck with the PC by SHA-256, hashing both sides at once, and deletes the ones
/// that differ on the Deck so the next send replaces them. Returns the paths that differed.
pub fn verify(deck: &dyn Deck, dir: &Path, game: &str, rels: &[String], known: &Hashes) -> Result<Vec<String>> {
    if rels.is_empty() {
        return Ok(Vec::new());
    }
    let (remote, local) = std::thread::scope(|scope| {
        let local = scope
            .spawn(|| rels.iter().map(|rel| known.get(rel).map_or_else(|| hash_file(&dir.join(rel)), |hash| Ok(hash.clone())).map(|hash| (rel.clone(), hash))).collect::<Result<BTreeMap<_, _>>>());
        let remote = deck.hashes(game, rels);
        (remote, local.join().unwrap_or_else(|_| Err("Hashing on the PC stopped.".into())))
    });
    let (remote, local) = (remote?, local?);
    let bad: Vec<String> = rels.iter().filter(|rel| remote.get(*rel) != local.get(*rel)).cloned().collect();
    if !bad.is_empty() {
        deck.delete(game, &bad)?;
    }
    Ok(bad)
}

/// Brings one game's copy in step with the PC folder, then checks every file it sent by SHA-256 and
/// sends any that did not arrive intact once more. Returns the bytes sent.
pub fn send(deck: &dyn Deck, dir: &Path, game: &str, title: &str, remote: &Remote, tick: Tick) -> Result<u64> {
    let local = local(dir)?;
    if local.is_empty() {
        return Err(format!("{} is empty, so there is nothing to copy.", dir.display()).into());
    }
    let mut remote = remote.clone();
    let mut sent = 0;
    for attempt in 0..2 {
        let plan = plan(&local, &remote);
        if plan.done() {
            return Ok(sent);
        }
        if attempt == 0 {
            check_space(&plan, deck.free()?, title)?;
        }
        let started = std::time::Instant::now();
        let (bytes, known) = transfer(deck, dir, game, &local, &plan, tick)?;
        sent += bytes;
        let sending = started.elapsed();
        let rels: Vec<String> = plan.small.iter().cloned().chain(plan.big.iter().map(|(rel, _)| rel.clone())).collect();
        let bad = verify(deck, dir, game, &rels, &known)?;
        tracing::info!(game, bytes, sending_ms = sending.as_millis() as u64, checking_ms = started.elapsed().checked_sub(sending).unwrap().as_millis() as u64, "Send to Deck: sent and checked");
        if bad.is_empty() {
            return Ok(sent);
        }
        tracing::warn!(?bad, "Send to Deck: files did not arrive intact, sending them again");
        remote = Remote { files: local.iter().filter(|(rel, _)| !bad.contains(rel)).map(|(rel, entry)| (rel.clone(), *entry)).collect(), parts: BTreeMap::new() };
    }
    Err(format!("Some files of {title} did not arrive intact on the Deck twice in a row. Check the WiFi and the Deck's storage, then send it again.").into())
}

/// Progress while sending: bytes done of bytes to send. Returns an error to stop (cancel).
pub type Tick<'a> = &'a mut dyn FnMut(u64, u64) -> Result<()>;

fn transfer(deck: &dyn Deck, dir: &Path, game: &str, local: &Manifest, plan: &Plan, tick: Tick) -> Result<(u64, Hashes)> {
    if !plan.delete.is_empty() {
        deck.delete(game, &plan.delete)?;
    }
    let total = plan.to_send;
    let mut sent = 0u64;
    let mut known = Hashes::new();
    if !plan.small.is_empty() {
        deck.untar(game, &mut |out| {
            let mut builder = tar::Builder::new(out);
            for rel in &plan.small {
                let path = dir.join(rel);
                let file = std::fs::File::open(&path).map_err(|error| format!("Fit could not read {}: {error}", path.display()))?;
                let meta = file.metadata().text()?;
                let mut header = tar::Header::new_gnu();
                header.set_size(meta.len());
                header.set_mtime(u64::try_from(mtime(&meta)).unwrap_or(0));
                header.set_mode(0o644);
                header.set_entry_type(tar::EntryType::Regular);
                let mut hashing = Hashing::new(file.take(meta.len()));
                let reader = Counted { inner: &mut hashing, sent: &mut sent, total, tick: &mut *tick, last: 0 };
                builder.append_data(&mut header, rel, reader).map_err(|error| io_error(error, &path))?;
                known.insert(rel.clone(), hashing.hex());
            }
            builder.finish().map_err(|error| io_error(error, dir))?;
            Ok(())
        })?;
    }
    for (rel, offset) in &plan.big {
        let path = dir.join(rel);
        let entry = local[rel];
        deck.append(game, rel, *offset, entry, &mut |out| {
            let mut file = std::fs::File::open(&path).map_err(|error| format!("Fit could not read {}: {error}", path.display()))?;
            if file.metadata().text()?.len() != entry.size {
                return Err(format!("{rel} changed while it was being copied. It is sent again next time.").into());
            }
            // The part already on the Deck is hashed from the PC copy, at disk speed, so the
            // whole file's checksum is ready when the last byte is sent.
            let mut hashing = Hashing::new((&mut file).take(*offset));
            std::io::copy(&mut hashing, &mut std::io::sink()).map_err(|error| io_error(error, &path))?;
            let hasher = hashing.hasher;
            let mut hashing = Hashing { inner: (&mut file).take(entry.size - offset), hasher };
            let mut reader = Counted { inner: &mut hashing, sent: &mut sent, total, tick: &mut *tick, last: 0 };
            let mut buffer = vec![0u8; CHUNK];
            loop {
                let read = reader.read(&mut buffer).map_err(|error| io_error(error, &path))?;
                if read == 0 {
                    break;
                }
                out.write_all(&buffer[..read]).map_err(|error| io_error(error, &path))?;
            }
            known.insert(rel.clone(), hashing.hex());
            Ok(())
        })?;
    }
    tick(total, total)?;
    Ok((sent, known))
}

fn io_error(error: std::io::Error, path: &Path) -> crate::AppError {
    let text = error.to_string();
    if text == crate::steps::CANCELLED {
        return text.into();
    }
    format!("Copying {} stopped: {text}", path.display()).into()
}

/// Counts bytes as they are read and reports progress about every 4 MB.
struct Counted<'a, R> {
    inner: R,
    sent: &'a mut u64,
    total: u64,
    tick: &'a mut dyn FnMut(u64, u64) -> Result<()>,
    last: u64,
}

impl<R: Read> Read for Counted<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let read = self.inner.read(buffer)?;
        *self.sent += read as u64;
        if *self.sent - self.last >= TICK || read == 0 {
            self.last = *self.sent;
            (self.tick)(*self.sent, self.total).map_err(|error| std::io::Error::other(error.to_string()))?;
        }
        Ok(read)
    }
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

/// The Deck over ssh, through the same connection as the Deck sync.
pub struct SshRemote<'a> {
    files: &'a dyn crate::deck::Files,
}

impl<'a> SshRemote<'a> {
    pub fn new(files: &'a dyn crate::deck::Files) -> Self {
        Self { files }
    }
}

fn dir_of(game: &str) -> String {
    crate::deck::sh(&format!("{ROOT}/{game}"))
}

impl Deck for SshRemote<'_> {
    fn home(&self) -> Result<String> {
        let home = self.files.shell("printf %s \"$HOME\"")?;
        if !home.starts_with('/') {
            return Err("The Deck did not say where its home folder is.".into());
        }
        Ok(home)
    }

    fn listing(&self) -> Result<Vec<u8>> {
        let script = format!("r={}; [ -d \"$r\" ] && cd \"$r\" && find . -mindepth 2 -type f -printf '%P\\0%s\\0%T@\\0'; true", crate::deck::sh(ROOT));
        Ok(self.files.shell(&script)?.into_bytes())
    }

    fn free(&self) -> Result<u64> {
        let text = self.files.shell("mkdir -p \"$HOME\"/Games && df -B1 --output=avail \"$HOME\"/Games | tail -1")?;
        text.trim().parse().map_err(|_| format!("The Deck did not report its free space ({}).", text.trim()).into())
    }

    fn delete(&self, game: &str, rels: &[String]) -> Result<()> {
        let mut list = Vec::new();
        for rel in rels {
            list.extend(rel.as_bytes());
            list.push(0);
        }
        self.files.stream(&format!("cd {} && xargs -0 -r rm -f -- && find . -mindepth 1 -type d -empty -delete", dir_of(game)), &mut |out| out.write_all(&list).text()).map(|_| ())
    }

    fn untar(&self, game: &str, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<()> {
        self.files.stream(&format!("set -o pipefail; d={}; mkdir -p \"$d\" && tar -x -f - -C \"$d\" --no-same-owner --no-same-permissions", dir_of(game)), feed).map(|_| ())
    }

    fn append(&self, game: &str, rel: &str, offset: u64, entry: Entry, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<()> {
        let script = format!(
            "f={}; p=\"$f{PART}\"; mkdir -p \"$(dirname \"$f\")\" && touch \"$p\" && truncate -s {offset} \"$p\" && cat >> \"$p\" && [ \"$(stat -c %s \"$p\")\" = {size} ] && touch -m -d @{mtime} \"$p\" && mv -f \"$p\" \"$f\"",
            crate::deck::sh(&format!("{ROOT}/{game}/{rel}")),
            size = entry.size,
            mtime = entry.mtime
        );
        self.files.stream(&script, feed).map(|_| ())
    }

    fn remove_game(&self, game: &str) -> Result<()> {
        self.files.shell(&format!("rm -rf -- {}", dir_of(game))).map(|_| ())
    }

    fn running(&self, game: &str, appid: u32) -> Result<bool> {
        // The patterns go in on standard input, so no process's own command line contains them.
        let patterns = running_patterns(game, appid);
        let out = self
            .files
            .stream("t=$(mktemp) && cat > \"$t\" && { ps -eo args= | grep -qF -f \"$t\" && echo running || echo idle; }; rm -f \"$t\"", &mut |out| out.write_all(patterns.as_bytes()).text())?;
        Ok(out.trim() == "running")
    }

    fn hashes(&self, game: &str, rels: &[String]) -> Result<BTreeMap<String, String>> {
        let mut list = Vec::new();
        for rel in rels {
            list.extend(rel.as_bytes());
            list.push(0);
        }
        let out = self.files.stream(&format!("cd {} && xargs -0 -r sha256sum -z -- 2>/dev/null; true", dir_of(game)), &mut |out| out.write_all(&list).text())?;
        Ok(parse_hashes(&out))
    }
}

/// What a running copy looks like in `ps`: Steam's launch line, or a path inside its folder.
pub fn running_patterns(game: &str, appid: u32) -> String {
    let windows = ROOT.replace('/', r"\");
    format!("AppId={appid} \n/{ROOT}/{game}/\n\\{windows}\\{game}\\\n")
}

/// Reads `sha256sum -z` output: `hash  path` records ended by NUL, so any file name works.
pub fn parse_hashes(text: &str) -> BTreeMap<String, String> {
    text.split('\0').filter_map(|record| record.split_once("  ")).filter(|(hash, _)| hash.len() == 64).map(|(hash, rel)| (rel.to_owned(), hash.to_owned())).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::BTreeMap};

    /// An in-memory Deck that can drop the link after some bytes, lose power, or run out of space.
    #[derive(Default)]
    struct FakeDeck {
        files: RefCell<BTreeMap<String, (Vec<u8>, i64)>>,
        /// Bytes the link carries before it drops.
        budget: RefCell<Option<u64>>,
        free: u64,
    }

    fn unique() -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fit-copy-{}-{:?}", std::process::id(), std::thread::current().id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    impl FakeDeck {
        fn new() -> Self {
            Self { free: 100 * 1024 * 1024 * 1024, ..Self::default() }
        }
        fn remote(&self, game: &str) -> Remote {
            let mut listing = Vec::new();
            for (path, (bytes, time)) in self.files.borrow().iter() {
                listing.extend(format!("{path}\0{}\0{time}.5\0", bytes.len()).as_bytes());
            }
            parse_listing(&listing).remove(game).unwrap_or_default()
        }
        /// Takes bytes from a feed, stopping where the link drops.
        fn carry(&self, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> (Vec<u8>, Result<()>) {
            struct Link<'a> {
                data: Vec<u8>,
                budget: &'a RefCell<Option<u64>>,
            }
            impl Write for Link<'_> {
                fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
                    let mut budget = self.budget.borrow_mut();
                    let take = budget.map_or(buffer.len(), |left| buffer.len().min(left as usize));
                    if take == 0 && !buffer.is_empty() {
                        return Err(std::io::Error::other("Connection reset"));
                    }
                    if let Some(left) = budget.as_mut() {
                        *left -= take as u64;
                    }
                    self.data.extend(&buffer[..take]);
                    Ok(take)
                }
                fn flush(&mut self) -> std::io::Result<()> {
                    Ok(())
                }
            }
            let mut link = Link { data: Vec::new(), budget: &self.budget };
            let result = feed(&mut link);
            (link.data, result)
        }
    }

    impl Deck for FakeDeck {
        fn home(&self) -> Result<String> {
            Ok("/home/deck".into())
        }
        fn listing(&self) -> Result<Vec<u8>> {
            Ok(Vec::new())
        }
        fn free(&self) -> Result<u64> {
            Ok(self.free)
        }
        fn delete(&self, game: &str, rels: &[String]) -> Result<()> {
            for rel in rels {
                self.files.borrow_mut().remove(&format!("{game}/{rel}"));
            }
            Ok(())
        }
        fn untar(&self, game: &str, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<()> {
            let (data, result) = self.carry(feed);
            // Like tar: whole entries land with their time, a cut entry lands short with the time of now.
            let mut archive = tar::Archive::new(std::io::Cursor::new(&data));
            if let Ok(entries) = archive.entries() {
                for entry in entries {
                    let Ok(mut entry) = entry else { break };
                    let path = entry.path().unwrap().to_string_lossy().into_owned();
                    let time = entry.header().mtime().unwrap() as i64;
                    let mut bytes = Vec::new();
                    let whole = entry.read_to_end(&mut bytes).is_ok() && bytes.len() as u64 == entry.header().size().unwrap();
                    self.files.borrow_mut().insert(format!("{game}/{path}"), (bytes, if whole { time } else { 1 }));
                }
            }
            result
        }
        fn append(&self, game: &str, rel: &str, offset: u64, entry: Entry, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<()> {
            let part = format!("{game}/{rel}{PART}");
            let mut bytes = self.files.borrow_mut().remove(&part).map_or_default(|(bytes, _)| bytes);
            bytes.truncate(offset as usize);
            let (data, result) = self.carry(feed);
            bytes.extend(data);
            if result.is_ok() && bytes.len() as u64 == entry.size {
                self.files.borrow_mut().insert(format!("{game}/{rel}"), (bytes, entry.mtime));
            } else {
                self.files.borrow_mut().insert(part, (bytes, 1));
            }
            result
        }
        fn remove_game(&self, game: &str) -> Result<()> {
            self.files.borrow_mut().retain(|path, _| !path.starts_with(&format!("{game}/")));
            Ok(())
        }
        fn running(&self, _: &str, _: u32) -> Result<bool> {
            Ok(false)
        }
        fn hashes(&self, game: &str, rels: &[String]) -> Result<BTreeMap<String, String>> {
            use sha2::{Digest, Sha256};
            let files = self.files.borrow();
            Ok(rels.iter().filter_map(|rel| files.get(&format!("{game}/{rel}")).map(|(bytes, _)| (rel.clone(), hex(&Sha256::digest(bytes))))).collect())
        }
    }

    fn game_folder() -> std::path::PathBuf {
        let dir = unique().join("Hades");
        std::fs::create_dir_all(dir.join("Content")).unwrap();
        std::fs::write(dir.join("Hades.exe"), vec![1u8; 5000]).unwrap();
        std::fs::write(dir.join("Content/a.pak"), vec![2u8; 300]).unwrap();
        std::fs::write(dir.join("Content/big.pak"), (0..BIG + 3 * 1024 * 1024).map(|index| (index % 251) as u8).collect::<Vec<_>>()).unwrap();
        dir
    }

    fn matches(deck: &FakeDeck, dir: &Path) -> bool {
        let local = local(dir).unwrap();
        let files = deck.files.borrow();
        local.iter().all(|(rel, _)| files.get(&format!("Hades/{rel}")).is_some_and(|(bytes, _)| *bytes == std::fs::read(dir.join(rel)).unwrap())) && !files.keys().any(|path| path.ends_with(PART))
    }

    fn send_all(deck: &FakeDeck, dir: &Path) -> Result<u64> {
        send(deck, dir, "Hades", "Hades", &deck.remote("Hades"), &mut |_, _| Ok(()))
    }

    #[test]
    fn a_fresh_copy_sends_everything_and_a_second_send_nothing() {
        let deck = FakeDeck::new();
        let dir = game_folder();
        let size: u64 = local(&dir).unwrap().values().map(|entry| entry.size).sum();
        assert_eq!(send_all(&deck, &dir).unwrap(), size);
        assert!(matches(&deck, &dir));
        assert!(plan(&local(&dir).unwrap(), &deck.remote("Hades")).done());
        assert_eq!(send_all(&deck, &dir).unwrap(), 0);
    }

    #[test]
    fn a_dropped_link_resumes_the_big_file_instead_of_starting_again() {
        let deck = FakeDeck::new();
        let dir = game_folder();
        let small = 5000 + 300;
        *deck.budget.borrow_mut() = Some(small + 10 * 1024 + 2 * 1024 * 1024);
        assert!(send_all(&deck, &dir).is_err(), "the link dropped");
        let remote = deck.remote("Hades");
        assert!(remote.parts.contains_key("Content/big.pak"), "the part is kept: {remote:?}");
        *deck.budget.borrow_mut() = None;
        let resent = send_all(&deck, &dir).unwrap();
        let big = BIG + 3 * 1024 * 1024;
        assert!(resent < big, "only the rest of the big file is sent again ({resent} of {big})");
        assert!(matches(&deck, &dir));
    }

    #[test]
    fn a_part_torn_by_power_loss_is_sent_again_from_before_the_tear() {
        let deck = FakeDeck::new();
        let dir = game_folder();
        let big = (BIG + 3 * 1024 * 1024) as usize;
        let mut torn: Vec<u8> = std::fs::read(dir.join("Content/big.pak")).unwrap()[..big - 1024].to_vec();
        let tail = torn.len() - 100 * 1024;
        torn[tail..].fill(0);
        deck.files.borrow_mut().insert(format!("Hades/Content/big.pak{PART}"), (torn, 1));
        send_all(&deck, &dir).unwrap();
        assert!(matches(&deck, &dir), "the zeroed tail was replaced");
    }

    #[test]
    fn a_cut_small_file_never_counts_as_finished() {
        let deck = FakeDeck::new();
        let dir = game_folder();
        *deck.budget.borrow_mut() = Some(512 + 2000);
        assert!(send_all(&deck, &dir).is_err());
        let first = plan(&local(&dir).unwrap(), &deck.remote("Hades"));
        assert!(first.small.iter().any(|rel| rel == "Hades.exe") || first.small.iter().any(|rel| rel == "Content/a.pak"));
        *deck.budget.borrow_mut() = None;
        send_all(&deck, &dir).unwrap();
        assert!(matches(&deck, &dir));
    }

    #[test]
    fn changes_on_the_pc_are_sent_and_removed_files_are_deleted() {
        let deck = FakeDeck::new();
        let dir = game_folder();
        send_all(&deck, &dir).unwrap();
        std::fs::remove_file(dir.join("Content/a.pak")).unwrap();
        std::fs::write(dir.join("patch.dll"), b"new").unwrap();
        let plan = plan(&local(&dir).unwrap(), &deck.remote("Hades"));
        assert_eq!((plan.small.clone(), plan.delete.clone()), (vec!["patch.dll".to_owned()], vec!["Content/a.pak".to_owned()]));
        assert_eq!(send_all(&deck, &dir).unwrap(), 3);
        assert!(!deck.files.borrow().contains_key("Hades/Content/a.pak"));
        assert!(matches(&deck, &dir));
    }

    #[test]
    fn a_file_damaged_on_the_way_is_caught_by_its_checksum_and_sent_again() {
        let deck = FakeDeck::new();
        let dir = game_folder();
        send_all(&deck, &dir).unwrap();
        // Same size and time, different content: the quick check cannot see it, the checksum can.
        deck.files.borrow_mut().get_mut("Hades/Content/a.pak").unwrap().0[10] ^= 0xff;
        let bad = verify(&deck, &dir, "Hades", &["Content/a.pak".into(), "Hades.exe".into()], &Hashes::new()).unwrap();
        assert_eq!(bad, vec!["Content/a.pak".to_owned()]);
        assert!(!deck.files.borrow().contains_key("Hades/Content/a.pak"), "the damaged file is removed so it is sent again");
        send_all(&deck, &dir).unwrap();
        assert!(matches(&deck, &dir));
    }

    #[test]
    fn a_running_copy_is_found_by_app_id_or_by_its_folder() {
        let patterns = running_patterns("Hades", 42);
        let lines: Vec<&str> = patterns.lines().collect();
        assert_eq!(lines, vec!["AppId=42 ", "/Games/Fit/Hades/", r"\Games\Fit\Hades\"]);
        let ps = ["reaper SteamLaunch AppId=42 -- /home/deck/.steam/proton", r"Z:\home\deck\Games\Fit\Hades\x64\Hades.exe", "/home/deck/Games/Fit/Hades/x64/Hades.exe"];
        for line in ps {
            assert!(lines.iter().any(|pattern| line.contains(pattern)), "{line}");
        }
        assert!(!lines.iter().any(|pattern| "reaper SteamLaunch AppId=420 --".contains(pattern)), "another app ID does not match");
    }

    #[test]
    fn sha256sum_output_with_odd_names_is_read() {
        let hash = "a".repeat(64);
        let text = format!("{hash}  Content/a b\nc.pak\0{hash}  x.exe\0junk\0");
        let hashes = parse_hashes(&text);
        assert_eq!(hashes.len(), 2);
        assert_eq!(hashes["Content/a b\nc.pak"], hash);
    }

    #[test]
    fn a_full_deck_is_refused_before_anything_is_written() {
        let deck = FakeDeck { free: SLACK, ..FakeDeck::new() };
        let dir = game_folder();
        let error = send_all(&deck, &dir).unwrap_err().to_string();
        assert!(error.contains("Not enough space on the Deck for Hades"), "{error}");
        assert!(deck.files.borrow().is_empty());
    }

    #[test]
    fn space_counts_what_the_copy_already_holds() {
        let local: Manifest = [("a".into(), Entry { size: 10, mtime: 1 }), ("b".into(), Entry { size: 90, mtime: 1 })].into();
        let remote = Remote { files: [("a".into(), Entry { size: 10, mtime: 1 })].into(), parts: [("b".into(), 40)].into() };
        let plan = plan(&local, &remote);
        assert_eq!(plan.grows, 50);
        assert!(check_space(&plan, SLACK + 50, "x").is_ok());
        assert!(check_space(&plan, SLACK + 49, "x").is_err());
    }

    #[test]
    fn a_cancel_stops_the_copy_and_keeps_what_was_sent() {
        let deck = FakeDeck::new();
        let dir = game_folder();
        let result = send(&deck, &dir, "Hades", "Hades", &Remote::default(), &mut |sent, _| if sent > 1024 * 1024 { Err(crate::steps::CANCELLED.into()) } else { Ok(()) });
        assert_eq!(result.unwrap_err().to_string(), crate::steps::CANCELLED);
        assert!(!deck.files.borrow().is_empty());
        send_all(&deck, &dir).unwrap();
        assert!(matches(&deck, &dir));
    }

    #[test]
    fn listing_parses_odd_names_and_parts() {
        let listing = b"Hades/Content/a b\tc.pak\x0012\x001700000000.25\x00Hades/big.pak.fit-part\x0099\x001.0\x00Other/x\x001\x002\x00broken";
        let games = parse_listing(listing);
        assert_eq!(games["Hades"].files["Content/a b\tc.pak"], Entry { size: 12, mtime: 1_700_000_000 });
        assert_eq!(games["Hades"].parts["big.pak"], 99);
        assert_eq!(games.len(), 2);
    }

    #[test]
    fn times_within_two_seconds_match() {
        assert!(Entry { size: 1, mtime: 10 }.same(Entry { size: 1, mtime: 12 }));
        assert!(!Entry { size: 1, mtime: 10 }.same(Entry { size: 1, mtime: 13 }));
        assert!(!Entry { size: 2, mtime: 10 }.same(Entry { size: 1, mtime: 10 }));
    }

    #[test]
    fn shortcuts_replace_only_this_games_copy_and_keep_play_time() {
        use crate::deck::Node;
        let wanted = shortcut("/home/deck", "Hades", "Hades", "Hades.exe", "", "-dx12", "On the Deck");
        let stream = crate::deck::shortcut(&crate::deck::Wanted { title: "Hades".into(), steam: false, art: vec![] }, "PC", &crate::deck::Stream::default(), "PC");
        let placed = place_shortcut(std::slice::from_ref(&stream), "/home/deck", "Hades", Some(wanted.clone())).unwrap();
        assert_eq!(placed.len(), 2, "the streaming shortcut stays");
        let mut later = placed[1].clone();
        later.iter_mut().find(|(key, _)| key == "LastPlayTime").unwrap().1 = Node::Int(5);
        assert_eq!(place_shortcut(&[stream.clone(), later], "/home/deck", "Hades", Some(wanted)), None, "unchanged, so play time is kept");
        assert_eq!(place_shortcut(&placed, "/home/deck", "Hades", None).unwrap(), vec![stream]);
        assert!(crate::deck::owned(&placed[0]) && !crate::deck::owned(&placed[1]), "the Deck sync never removes a copy's shortcut");
    }

    #[test]
    fn proton_is_turned_on_once() {
        let config = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"CompatToolMapping\"\n\t\t{\n\t\t\t\"0\"\n\t\t\t{\n\t\t\t\t\"name\"\t\t\"proton_9\"\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let next = compat(config, 2_147_483_999).unwrap();
        assert!(next.contains("\"2147483999\"") && next.contains("proton_experimental") && next.contains("proton_9"));
        assert_eq!(compat(&next, 2_147_483_999), None);
        assert_eq!(compat("\"x\" { }", 1), None);
    }

    fn stream_tile(title: &str) -> crate::deck::Fields {
        crate::deck::shortcut(&crate::deck::Wanted { title: title.into(), steam: false, art: Vec::new() }, "PC", &crate::deck::Stream::default(), "PC · Non-Steam")
    }

    #[allow(clippy::unnecessary_wraps, reason = "the shape tiles() takes")]
    fn stream_launch(title: &str) -> Option<Launch> {
        let fields = stream_tile(title);
        let get = |name: &str| text_field(&fields, name).unwrap_or_default().to_owned();
        Some(Launch { exe: get("Exe"), start: get("StartDir"), args: get("LaunchOptions") })
    }

    fn want(game: &str, ready: bool) -> TileWant {
        TileWant { game: game.into(), title: game.into(), launch: ready.then(|| launch("/home/deck", game, &format!("{game}.exe"), "", "")), collection: "On the Deck".into() }
    }

    fn count_named(entries: &[crate::deck::Fields], title: &str) -> usize {
        entries.iter().filter(|fields| text_field(fields, "AppName") == Some(title)).count()
    }

    #[test]
    fn one_tile_a_complete_copy_takes_over_the_streaming_tile_and_gives_it_back() {
        let home = "/home/deck";
        let before = vec![stream_tile("Hades")];
        let done = tiles(&before, home, &[want("Hades", true)], true, &stream_launch);
        let entries = done.entries.expect("the streaming tile now plays the copy");
        assert_eq!(count_named(&entries, "Hades"), 1, "still one tile");
        assert_eq!(text_field(&entries[0], "Exe"), Some("\"/home/deck/Games/Fit/Hades/Hades.exe\""));
        assert_eq!(text_field(&entries[0], "DevkitGameID"), Some(crate::deck::MARKER), "it stays the streaming tile, with its art and collections");
        assert_eq!(done.proton_on, vec![crate::deck::appid("Hades")]);
        assert_eq!(tiles(&entries, home, &[want("Hades", true)], true, &stream_launch).entries, None, "a second run changes nothing");
        // Copy not complete any more (stopped, failed, removed): back to streaming.
        let back = tiles(&entries, home, &[want("Hades", false)], true, &stream_launch);
        assert_eq!(back.entries.unwrap(), before);
        assert_eq!(back.proton_off, vec![crate::deck::appid("Hades")]);
    }

    #[test]
    fn a_tile_for_each_puts_the_copy_next_to_the_stream_only_when_complete() {
        let home = "/home/deck";
        let before = vec![stream_tile("Hades")];
        assert_eq!(tiles(&before, home, &[want("Hades", false)], false, &stream_launch).entries, None, "no tile for a half copy");
        let entries = tiles(&before, home, &[want("Hades", true)], false, &stream_launch).entries.unwrap();
        assert_eq!(count_named(&entries, "Hades"), 2);
        assert_eq!(entries[0], before[0], "the streaming tile is untouched");
        let gone = tiles(&entries, home, &[want("Hades", false)], false, &stream_launch).entries.unwrap();
        assert_eq!(gone, before, "the copy tile goes away when the copy is not complete");
    }

    #[test]
    fn a_game_that_does_not_stream_gets_its_own_tile_and_stale_copy_tiles_are_removed() {
        let home = "/home/deck";
        let entries = tiles(&[], home, &[want("Celeste", true)], true, &stream_launch).entries.unwrap();
        assert_eq!(count_named(&entries, "Celeste"), 1);
        assert_eq!(text_field(&entries[0], "DevkitGameID"), Some(MARKER));
        // The game is no longer kept on the Deck: its tile goes.
        assert_eq!(tiles(&entries, home, &[], true, &stream_launch).entries.unwrap(), Vec::<crate::deck::Fields>::new());
    }

    #[test]
    fn proton_is_turned_off_again() {
        let config = "\"InstallConfigStore\"\n{\n\t\"Software\"\n\t{\n\t\t\"CompatToolMapping\"\n\t\t{\n\t\t\t\"0\"\n\t\t\t{\n\t\t\t\t\"name\"\t\t\"proton_9\"\n\t\t\t}\n\t\t}\n\t}\n}\n";
        let on = compat(config, 2_147_483_999).unwrap();
        assert_eq!(uncompat(&on, 2_147_483_999).as_deref(), Some(config));
        assert_eq!(uncompat(config, 2_147_483_999), None);
    }

    #[test]
    fn the_sleep_lock_ends_by_itself_and_never_watches_itself() {
        let script = keep_awake_script();
        assert!(script.contains("systemd-run --user") && script.contains("--what=sleep:idle"));
        assert!(script.contains("-lt 120"), "it ends two minutes after the copy stops");
        assert!(script.contains("[G]ames/Fit/") && !script.contains("'Games/Fit/"), "the watch must not match itself");
        assert!(script.contains("$$idle") && !script.contains("/idle=0"), "systemd must not expand the loop's variable, and it is not a path");
    }

    #[test]
    fn folder_names_are_safe() {
        assert_eq!(folder_name(Path::new(r"D:\Games\Hades II")).unwrap(), "Hades II");
        assert!(folder_name(Path::new("")).is_err());
    }
}
