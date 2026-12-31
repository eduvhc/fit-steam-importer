use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Entry {
    pub size: u64,
    pub mtime: i64,
}

impl Entry {
    pub(super) fn same(self, other: Entry) -> bool {
        self.size == other.size && (self.mtime - other.mtime).abs() <= 2
    }
}

pub type Manifest = BTreeMap<String, Entry>;

/// The folder name a game gets on the Deck: its PC folder name, made safe for a path.
pub fn folder_name(folder: &Path) -> Result<String> {
    let name: String =
        folder.file_name().and_then(std::ffi::OsStr::to_str).ok_or("Choose a game folder with a valid name.")?.chars().map(|c| if c == '/' || c == '\\' || c.is_control() { '_' } else { c }).collect();
    let name = name.trim().to_owned();
    if name.is_empty() || name == "." || name == ".." {
        return Err("This game has no folder that can be copied.".into());
    }
    Ok(name)
}

pub(crate) fn relative_name(path: &Path) -> Result<String> {
    let name = path.to_str().ok_or("Rename files with invalid Unicode before copying.")?;
    if path.components().any(|part| !matches!(part, std::path::Component::Normal(_))) || (cfg!(unix) && name.contains('\\')) {
        return Err(format!("Unsupported Deck path: {name}").into());
    }
    Ok(name.replace('\\', "/"))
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
        let rel = relative_name(item.path().strip_prefix(dir).text()?)?;
        if rel.ends_with(PART) {
            continue;
        }
        manifest.insert(rel, Entry { size: meta.len(), mtime: mtime(&meta) });
    }
    Ok(manifest)
}

pub(super) fn mtime(meta: &std::fs::Metadata) -> i64 {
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

/// Paths skipped by the quick check that still need hashes after an interruption.
pub fn retained(local: &Manifest, remote: &Remote) -> Vec<String> {
    local.iter().filter(|(rel, entry)| remote.files.get(*rel).is_some_and(|there| there.same(**entry))).map(|(rel, _)| rel.clone()).collect()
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
    // A replacement and the previous version coexist until the final rename.
    let mut peak = plan.total;
    let mut occupied = plan.total;
    for (rel, _) in plan.big.iter().rev() {
        let old = remote.files.get(rel).map_or(0, |entry| entry.size);
        let part = remote.parts.get(rel).copied().unwrap_or_default();
        occupied += old;
        peak = peak.max(occupied);
        occupied = occupied - local[rel].size + part;
    }
    plan.grows = peak.saturating_sub(remote.bytes());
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
