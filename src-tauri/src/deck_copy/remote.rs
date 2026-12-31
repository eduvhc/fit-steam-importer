use super::*;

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
        let script = format!("export LC_ALL=C; r={}; if [ -d \"$r\" ]; then cd \"$r\" && find . -mindepth 2 -type f -printf '%P\\0%s\\0%T@\\0'; fi", crate::deck::sh(ROOT));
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
        if game.is_empty() || game == "." || game == ".." || game.contains(['/', '\\']) {
            return Err("Invalid Deck folder.".into());
        }
        self.files.shell(&format!("rm -rf -- {}", dir_of(game))).map(|_| ())
    }

    fn running(&self, game: &str, appid: u32) -> Result<bool> {
        // The patterns go in on standard input, so no process's own command line contains them.
        let patterns = running_patterns(game, appid);
        let out = self
            .files
            .stream("t=$(mktemp) && cat > \"$t\" && { ps -eo args= | grep -qF -f \"$t\" && echo running || echo idle; }; rm -f \"$t\"", &mut |out| out.write_all(patterns.as_bytes()).text())?;
        match out.trim() {
            "running" => Ok(true),
            "idle" => Ok(false),
            _ => Err("Could not check whether the game is running on the Deck.".into()),
        }
    }

    fn hashes(&self, game: &str, rels: &[String]) -> Result<BTreeMap<String, String>> {
        let mut list = Vec::new();
        for rel in rels {
            list.extend(rel.as_bytes());
            list.push(0);
        }
        let out = self.files.stream(&format!("cd {} && xargs -0 -r sha256sum -z --", dir_of(game)), &mut |out| out.write_all(&list).text())?;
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
    text.split('\0')
        .filter_map(|record| record.split_once(' ').and_then(|(hash, rest)| rest.strip_prefix([' ', '*']).map(|rel| (hash, rel))))
        .filter(|(hash, _)| hash.len() == 64 && hash.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(|(hash, rel)| (rel.to_owned(), hash.to_owned()))
        .collect()
}
