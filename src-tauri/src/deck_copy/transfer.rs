use super::*;
use std::io::Read;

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

pub(super) fn hex(bytes: &[u8]) -> String {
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
    let bad = differences(deck, dir, game, rels, known)?;
    if !bad.is_empty() {
        deck.delete(game, &bad)?;
    }
    Ok(bad)
}

/// Compare without modifying the playable copy. Callers must take its tile offline before repairs.
pub fn differences(deck: &dyn Deck, dir: &Path, game: &str, rels: &[String], known: &Hashes) -> Result<Vec<String>> {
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
    if rels.iter().any(|rel| !remote.contains_key(rel)) {
        return Err("The Deck did not return every checksum. No files were removed. Refresh the copy and try again.".into());
    }
    let bad: Vec<String> = rels.iter().filter(|rel| remote.get(*rel) != local.get(*rel)).cloned().collect();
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
        tick(0, plan.to_send)?;
        let (bytes, known) = transfer(deck, dir, game, &local, &plan, tick)?;
        sent += bytes;
        let sending = started.elapsed();
        let rels: Vec<String> = plan.small.iter().cloned().chain(plan.big.iter().map(|(rel, _)| rel.clone())).collect();
        let bad = verify(deck, dir, game, &rels, &known)?;
        tick(plan.to_send, plan.to_send)?;
        if local != self::local(dir)? {
            return Err(format!("{title} changed during the transfer. Send it again to finish the update.").into());
        }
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
                if meta.len() != local[rel].size || mtime(&meta) != local[rel].mtime {
                    return Err(format!("{rel} changed while copying. Try again.").into());
                }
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
            let meta = file.metadata().text()?;
            if meta.len() != entry.size || mtime(&meta) != entry.mtime {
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
