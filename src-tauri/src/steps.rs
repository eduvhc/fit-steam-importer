use crate::Result;
use serde::{Deserialize, Serialize};
use std::{
    path::Path,
    sync::{
        Mutex,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::Instant,
};

pub const CANCELLED: &str = "Cancelled.";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "kebab-case")]
pub enum StepId {
    Connect,
    Read,
    Plan,
    Artwork,
    Shortcuts,
    Collections,
    Restart,
    Verify,
    Check,
    Steam,
    Vibepollo,
    Forget,
    DeckQueue,
    Folder,
    Leftovers,
}

impl StepId {
    pub const SYNC: [StepId; 8] = [StepId::Connect, StepId::Read, StepId::Plan, StepId::Artwork, StepId::Shortcuts, StepId::Collections, StepId::Restart, StepId::Verify];
    pub const TEST: [StepId; 2] = [StepId::Connect, StepId::Read];
    pub const PLAN: [StepId; 3] = [StepId::Connect, StepId::Read, StepId::Plan];
    pub const UNINSTALL: [StepId; 7] = [StepId::Check, StepId::Steam, StepId::Vibepollo, StepId::Forget, StepId::DeckQueue, StepId::Folder, StepId::Leftovers];

    pub fn title(self) -> &'static str {
        match self {
            StepId::Connect => "Connecting",
            StepId::Read => "Reading the Deck's Steam state",
            StepId::Plan => "Planning",
            StepId::Artwork => "Uploading artwork",
            StepId::Shortcuts => "Writing shortcuts.vdf",
            StepId::Collections => "Writing collections",
            StepId::Restart => "Restarting Steam on the Deck",
            StepId::Verify => "Verifying",
            StepId::Check => "Checking the game is closed",
            StepId::Steam => "Removing the Steam shortcut and artwork",
            StepId::Vibepollo => "Removing the Vibepollo app and cover",
            StepId::Forget => "Updating collections and Fit's data",
            StepId::DeckQueue => "Steam Deck",
            StepId::Folder => "Removing the game folder",
            StepId::Leftovers => "Removing leftovers",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    Pending,
    Running,
    Done,
    Failed,
    Skipped,
    Cancelled,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Problem {
    pub title: String,
    pub hint: String,
    pub raw: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: StepId,
    pub title: String,
    pub status: Status,
    pub summary: String,
    pub details: Vec<String>,
    pub duration_ms: Option<u64>,
    pub done: Option<usize>,
    pub total: Option<usize>,
    pub bytes: Option<u64>,
    pub problem: Option<Problem>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub id: u64,
    pub kind: String,
    pub target: String,
    pub started: u64,
    pub outcome: String,
    pub steps: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, specta::Type)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Event {
    Start {
        run: Run,
    },
    Step {
        #[serde(rename = "runId")]
        run_id: u64,
        step: Step,
    },
    Finish {
        run: Run,
    },
}

pub trait Sink {
    fn emit(&self, event: &Event);
}

pub struct Silent;
impl Sink for Silent {
    fn emit(&self, _: &Event) {}
}

/// One plain sentence for any error: the same words in errors, the troubleshooter and reports.
pub fn sentence(error: &str) -> String {
    let problem = friendly(error);
    format!("{}. {}", problem.title, problem.hint)
}

pub fn friendly(error: &str) -> Problem {
    let lower = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    let (title, hint) = if error == CANCELLED {
        ("Cancelled", "You stopped the run between steps. Nothing after the last finished step was written.")
    } else if has(&["did not accept the password"]) {
        ("Wrong Deck password", "Open Settings → Steam Deck → Set up connection and enter the Deck password again. It is the one you set with passwd on the Deck.")
    } else if has(&["did not accept fit's key"]) {
        ("The Deck did not accept Fit's key", "Open Settings → Steam Deck → Set up connection and choose Use a key instead again.")
    } else if has(&["host key verification failed", "remote host identification has changed", "host key changed"]) {
        ("The Deck's SSH host key changed", "If you reset or reinstalled the Deck, open Settings → Steam Deck → Set up connection and choose Trust the new key.")
    } else if has(&["could not find", "could not resolve"]) {
        ("Deck not found", "Check the Deck's address, or use Find my Deck in Settings → Steam Deck → Set up connection.")
    } else if has(&["ssh is not turned on", "connection refused"]) {
        ("SSH is off on the Deck", "In Desktop Mode, open Konsole and run sudo systemctl enable --now sshd.")
    } else if has(&["no space left", "disk full", "not enough space", "disk quota"]) {
        ("The Deck is full", "Free some space on the Deck, then sync again. Nothing was half written: each file is only replaced once it is complete.")
    } else if has(&["access is denied", "os error 5", "read-only", "being used by another process", "os error 32"]) {
        ("Fit could not write a file", "Another program has it open, or it is read-only. Close Steam and try again; nothing was changed.")
    } else if has(&["agent refused", "permission denied (publickey", "did not provide a key", "no identities", "too many authentication failures"]) {
        ("SSH key unavailable — unlock Bitwarden", "Fit signs in with a key from your SSH agent. Unlock Bitwarden (or start the OpenSSH agent) and try again.")
    } else if has(&["connection to the deck dropped"]) {
        ("Connection to the Deck dropped", "What was already copied is kept. Send again when the Deck is back, and Fit continues from where it stopped.")
    } else if has(&["timed out", "did not answer", "no route", "not reachable", "network is unreachable", "connection reset", "connection closed"]) {
        ("Deck asleep or offline", "Wake the Steam Deck, keep it on the same network as this PC, and check its address in Settings → Integrations.")
    } else if has(&["openssh could not start"]) {
        (
            "OpenSSH client missing",
            if cfg!(windows) { "Add the OpenSSH Client optional feature in Windows Settings → System → Optional features." } else { "Install OpenSSH and make sure ssh is on your PATH." },
        )
    } else if has(&["no signed-in steam account"]) {
        ("No Steam account on the Deck", "Sign in to Steam on the Deck once, then try again.")
    } else if has(&["moonlight"]) {
        ("Moonlight is not ready on the Deck", "Install Moonlight from Discover on the Deck and pair it with this PC.")
    } else if has(&["address and user name"]) {
        ("Deck address missing", "Enter the Deck's address and user name in Settings → Integrations → Steam Deck.")
    } else if has(&["verification"]) {
        ("The Deck does not show the expected shortcuts", "Run Sync now again. If it repeats, open Details and check the Deck's shortcuts.vdf.")
    } else if has(&["is running. close the game"]) {
        ("The game is running", "Close the game, then try again.")
    } else if has(&["link or junction", "drive root", "is outside", "not in a place fit cleans up"]) {
        ("Fit refused an unsafe path", "Fit only removes real folders inside the games folder or the listed leftover places.")
    } else if has(&["recycle bin"]) {
        ("The Recycle Bin did not take the folder", "Close any program using files in the folder, or turn on Delete permanently in Settings.")
    } else if has(&["exit steam", "steam opened", "steam account changed"]) {
        ("Steam is busy", "Exit Steam, or turn on Restart idle Steam automatically, then try again.")
    } else if has(&["leftover(s) could not be removed"]) {
        ("Some leftovers were kept", "The game itself was removed. Open Details for the folders that could not be removed.")
    } else if has(&["deck"]) {
        ("The Deck command failed", "Open Details for the Deck's own message.")
    } else {
        ("The step failed", "Open Details for the full message.")
    };
    Problem { title: title.into(), hint: hint.into(), raw: raw_stderr(error) }
}

fn raw_stderr(error: &str) -> String {
    if let Some(rest) = error.strip_prefix("The Deck command failed: ") {
        return rest.to_owned();
    }
    if error.ends_with(')')
        && let Some(start) = error.find(". (")
    {
        return error[start + 3..error.len() - 1].to_owned();
    }
    error.to_owned()
}

static NEXT: AtomicU64 = AtomicU64::new(1);
static CANCEL: AtomicBool = AtomicBool::new(false);
static ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST: Mutex<Option<Run>> = Mutex::new(None);

pub fn request_cancel() -> bool {
    if !ACTIVE.load(Ordering::SeqCst) {
        return false;
    }
    CANCEL.store(true, Ordering::SeqCst);
    true
}

pub fn cancel_flag() -> &'static AtomicBool {
    &CANCEL
}

pub struct Active;
impl Active {
    pub fn claim() -> Result<Self> {
        if ACTIVE.swap(true, Ordering::SeqCst) {
            return Err("A Steam Deck run is already in progress.".into());
        }
        CANCEL.store(false, Ordering::SeqCst);
        Ok(Active)
    }
}
impl Drop for Active {
    fn drop(&mut self) {
        CANCEL.store(false, Ordering::SeqCst);
        ACTIVE.store(false, Ordering::SeqCst);
    }
}

pub fn remember(run: &Run) {
    if let Ok(mut last) = LAST.lock() {
        *last = Some(run.clone());
    }
}

pub fn save_last(dir: &Path, run: &Run) {
    remember(run);
    if let Ok(bytes) = serde_json::to_vec(run) {
        let _ = crate::system::write_atomic(&dir.join("deck-run.json"), &bytes);
    }
}

pub fn last(dir: Option<&Path>) -> Option<Run> {
    if let Some(run) = LAST.lock().ok().and_then(|last| last.clone()) {
        return Some(run);
    }
    let bytes = std::fs::read(dir?.join("deck-run.json")).ok()?;
    serde_json::from_slice(&bytes).ok()
}

pub struct Tracker<'a> {
    run: Run,
    sink: &'a dyn Sink,
    cancel: Option<&'a AtomicBool>,
    current: Option<(usize, Instant)>,
    committed: bool,
}

impl Tracker<'static> {
    pub fn silent() -> Self {
        Tracker::new("silent", "", &[], &Silent, None)
    }
}

impl<'a> Tracker<'a> {
    pub fn new(kind: &str, target: &str, ids: &[StepId], sink: &'a dyn Sink, cancel: Option<&'a AtomicBool>) -> Self {
        let steps = ids
            .iter()
            .map(|id| Step {
                id: *id,
                title: id.title().into(),
                status: Status::Pending,
                summary: String::new(),
                details: Vec::new(),
                duration_ms: None,
                done: None,
                total: None,
                bytes: None,
                problem: None,
            })
            .collect();
        let started = crate::now();
        let run = Run { id: NEXT.fetch_add(1, Ordering::SeqCst), kind: kind.into(), target: target.into(), started, outcome: "running".into(), steps };
        if !ids.is_empty() {
            sink.emit(&Event::Start { run: run.clone() });
        }
        Tracker { run, sink, cancel, current: None, committed: false }
    }

    pub fn run(&self) -> &Run {
        &self.run
    }

    fn emit(&self, index: usize) {
        self.sink.emit(&Event::Step { run_id: self.run.id, step: self.run.steps[index].clone() });
    }

    fn index(&self, id: StepId) -> Option<usize> {
        self.run.steps.iter().position(|step| step.id == id)
    }

    pub fn cancelled(&self) -> bool {
        !self.committed && self.cancel.is_some_and(|flag| flag.load(Ordering::SeqCst))
    }

    pub fn checkpoint(&self) -> Result<()> {
        if self.cancelled() { Err(CANCELLED.into()) } else { Ok(()) }
    }

    pub fn begin(&mut self, id: StepId, summary: impl Into<String>) -> Result<()> {
        self.checkpoint()?;
        let Some(index) = self.index(id) else { return Ok(()) };
        let step = &mut self.run.steps[index];
        step.status = Status::Running;
        step.summary = summary.into();
        self.current = Some((index, Instant::now()));
        self.emit(index);
        Ok(())
    }

    pub fn detail(&mut self, line: impl Into<String>) {
        let Some((index, _)) = self.current else { return };
        self.run.steps[index].details.push(line.into());
    }

    pub fn progress(&mut self, done: usize, total: usize, bytes: u64, summary: impl Into<String>) {
        let Some((index, _)) = self.current else { return };
        let step = &mut self.run.steps[index];
        step.done = Some(done);
        step.total = Some(total);
        step.bytes = Some(bytes);
        step.summary = summary.into();
        self.emit(index);
    }

    pub fn commit(&mut self) {
        self.committed = true;
    }

    pub fn done(&mut self, summary: impl Into<String>) {
        let Some((index, started)) = self.current.take() else { return };
        let step = &mut self.run.steps[index];
        step.status = Status::Done;
        step.summary = summary.into();
        step.duration_ms = Some(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX));
        self.emit(index);
    }

    pub fn skip(&mut self, id: StepId, summary: impl Into<String>) {
        let Some(index) = self.index(id) else { return };
        self.run.steps[index].status = Status::Skipped;
        self.run.steps[index].summary = summary.into();
        self.emit(index);
    }

    pub fn finish<T>(mut self, result: &Result<T>) -> Run {
        let cancelled = matches!(result, Err(error) if error == CANCELLED);
        if let Err(error) = result {
            let index = self.current.take().map(|(index, started)| (index, Some(started))).or_else(|| self.run.steps.iter().position(|step| step.status == Status::Pending).map(|index| (index, None)));
            if let Some((index, started)) = index {
                let step = &mut self.run.steps[index];
                step.status = if cancelled { Status::Cancelled } else { Status::Failed };
                step.duration_ms = started.map(|started| u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX));
                step.problem = Some(friendly(error));
                self.emit(index);
            }
        }
        for index in 0..self.run.steps.len() {
            if self.run.steps[index].status == Status::Pending {
                self.run.steps[index].status = Status::Skipped;
                self.emit(index);
            }
        }
        self.run.outcome = match result {
            Ok(_) => "done",
            Err(_) if cancelled => "cancelled",
            Err(_) => "failed",
        }
        .into();
        if !self.run.steps.is_empty() {
            self.sink.emit(&Event::Finish { run: self.run.clone() });
        }
        self.run
    }
}

pub fn seconds(ms: Option<u64>) -> String {
    ms.map_or_else(String::new, |ms| if ms < 1000 { format!("{ms} ms") } else { format!("{:.1} s", ms as f64 / 1000.0) })
}

pub fn bytes(count: u64) -> String {
    match count {
        0..=1023 => format!("{count} B"),
        1024..=1_048_575 => format!("{:.0} KB", count as f64 / 1024.0),
        1_048_576..=1_073_741_823 => format!("{:.1} MB", count as f64 / 1_048_576.0),
        _ => format!("{:.1} GB", count as f64 / 1_073_741_824.0),
    }
}

pub fn text_line(step: &Step) -> String {
    let mark = match step.status {
        Status::Done => "[ok]  ",
        Status::Failed => "[FAIL]",
        Status::Cancelled => "[stop]",
        Status::Skipped => "[skip]",
        Status::Running => "[..]  ",
        Status::Pending => "[ ]   ",
    };
    let mut line =
        format!("{mark} {:<31} {:>7}  {}", step.title, seconds(step.duration_ms), step.problem.as_ref().map_or(step.summary.as_str(), |problem| problem.title.as_str())).trim_end().to_owned();
    if let Some(problem) = &step.problem {
        line.push_str(&format!("\n       {}", problem.hint));
        if problem.raw != problem.title && !problem.raw.is_empty() {
            line.push_str(&format!("\n       Details: {}", problem.raw));
        }
    } else {
        for detail in &step.details {
            line.push_str(&format!("\n       {detail}"));
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_get_plain_titles_and_keep_stderr() {
        let timeout = friendly("The Steam Deck is not reachable. Wake it and check the address. (ssh: connect to host steamdeck.local port 22: Connection timed out)");
        assert_eq!(timeout.title, "Deck asleep or offline");
        assert_eq!(timeout.raw, "ssh: connect to host steamdeck.local port 22: Connection timed out");
        let auth = friendly("The SSH agent did not provide a key for the Deck. Unlock Bitwarden and try again. (deck@steamdeck.local: Permission denied (publickey).)");
        assert_eq!(auth.title, "SSH key unavailable — unlock Bitwarden");
        assert!(auth.raw.contains("Permission denied (publickey)"));
        assert_eq!(friendly("The Deck command failed: sign_and_send_pubkey: signing failed: agent refused operation").title, "SSH key unavailable — unlock Bitwarden");
        assert_eq!(friendly("The Steam Deck did not answer within 120 seconds.").title, "Deck asleep or offline");
        assert_eq!(friendly("The Deck command failed: boom").raw, "boom");
        assert_eq!(friendly(CANCELLED).title, "Cancelled");
    }

    #[test]
    fn durations_and_sizes_read_naturally() {
        assert_eq!(seconds(Some(250)), "250 ms");
        assert_eq!(seconds(Some(8100)), "8.1 s");
        assert_eq!(bytes(2048), "2 KB");
        assert_eq!(bytes(3_145_728), "3.0 MB");
        assert_eq!(bytes(4_265_000_000), "4.0 GB");
    }
}
