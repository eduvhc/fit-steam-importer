//! "Report a problem": a redacted diagnostic bundle, a preview, a prefilled GitHub issue and a zip the user saves.
//! Nothing is ever uploaded by Fit; the user submits the issue in the browser and attaches the zip themselves.
use crate::Result;
use regex::Regex;
use std::{path::Path, sync::OnceLock};

pub const REPO: &str = "https://github.com/eduvhc/fit-steam-importer";
/// SSH Toggle for Decky: switches the Deck's SSH on and off from the Quick Access Menu.
pub const SSH_TOGGLE: &str = "https://github.com/eduvhc/decky-ssh-toggle";
/// Browsers and GitHub accept longer, but past this a prefilled issue link starts to fail.
pub const URL_LIMIT: usize = 7000;
const LOG_TAIL: usize = 24 * 1024;

fn rules() -> &'static [(Regex, &'static str)] {
    static RULES: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    RULES.get_or_init(|| {
        [
            (r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----", "<private key>"),
            (r"(?i)\b(password|passwd|pass|pwd|secret|token|api[_-]?key|apikey|authorization|auth)(\s*[:=]\s*)(bearer\s+|basic\s+)?[^\s,;&]+", "$1$2<secret>"),
            (r"(?i)\bbearer\s+[A-Za-z0-9._~+/=-]{8,}", "Bearer <secret>"),
            (r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}", "<email>"),
            (r"(?i)\b(ssh-(ed25519|rsa)|ecdsa-sha2-[a-z0-9-]+)\s+[A-Za-z0-9+/=]{20,}", "$1 <key>"),
            (r"\b7656119\d{10}\b", "<steam-id>"),
            (r"(/(?:Users|home)/)[^/\s]+", "${1}<user>"),
            (r"(?i)(userdata[\\/])\d+", "${1}<account>"),
            (r"(?i)\b([A-Z]:[\\/]+(Users|Documents and Settings)[\\/]+)[^\\/\s:*?<>|]+", "${1}<user>"),
            (r"(/(home|Users)/)[^/\s]+", "${1}<user>"),
            (r"\b[A-Fa-f0-9]{32,}\b", "<secret>"),
            (r"(?i)\b(?:[0-9a-f]{1,4}:)+:(?:[0-9a-f]{1,4}:?)*(?:%\w+)?|(?i)\b(?:[0-9a-f]{1,4}:){7}[0-9a-f]{1,4}\b", "<ip>"),
            (r"\b(25[0-5]|2[0-4]\d|1?\d?\d)(\.(25[0-5]|2[0-4]\d|1?\d?\d)){3}\b", "<ip>"),
        ]
        .into_iter()
        .map(|(pattern, with)| (Regex::new(pattern).expect("redaction rule"), with))
        .collect()
    })
}

/// Removes private data: IP addresses, Steam IDs, emails, credentials, keys, user folders and any of `private`
/// (user names, the PC and Deck names, the Steam account and the Vibepollo user name).
pub fn redact(text: &str, private: &[String]) -> String {
    let mut out = text.to_owned();
    let mut words: Vec<&String> = private.iter().filter(|word| word.trim().chars().count() >= 3).collect();
    words.sort_by_key(|word| std::cmp::Reverse(word.len()));
    for word in words {
        if let Ok(pattern) = Regex::new(&format!(r"(?i)(^|[^A-Za-z0-9]){}($|[^A-Za-z0-9])", regex::escape(word.trim()))) {
            while pattern.is_match(&out) {
                out = pattern.replace_all(&out, "${1}<private>${2}").into_owned();
            }
        }
    }
    for (pattern, with) in rules() {
        out = pattern.replace_all(&out, *with).into_owned();
    }
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    let token = TOKEN.get_or_init(|| Regex::new(r"\b[A-Za-z0-9+_-]{32,}={0,2}").expect("token rule"));
    token
        .replace_all(&out, |found: &regex::Captures| {
            let text = &found[0];
            let mixed = text.chars().any(|c| c.is_ascii_digit()) && text.chars().any(|c| c.is_ascii_alphabetic());
            if mixed { "<secret>".to_owned() } else { text.to_owned() }
        })
        .into_owned()
}

/// The words only this PC knows: they are replaced wherever they show up, not just in paths.
pub fn private_words(settings: &crate::settings::Settings, steam_account: Option<String>, vibepollo_user: Option<String>) -> Vec<String> {
    let mut words = Vec::new();
    for name in ["USERNAME", "COMPUTERNAME", "USERDOMAIN"] {
        if let Ok(value) = std::env::var(name) {
            words.push(value);
        }
    }
    if !["deck", ""].contains(&settings.deck_user.as_str()) {
        words.push(settings.deck_user.clone());
    }
    if !["steamdeck", "steamdeck.local", ""].contains(&settings.deck_host.to_ascii_lowercase().as_str()) {
        words.push(settings.deck_host.clone());
    }
    words.extend(steam_account);
    words.extend(vibepollo_user);
    words.retain(|word| !word.trim().is_empty());
    words
}

/// The last part of a log, starting at a whole line.
pub fn tail(text: &str, limit: usize) -> &str {
    if text.len() <= limit {
        return text;
    }
    let mut start = text.len() - limit;
    while !text.is_char_boundary(start) {
        start += 1;
    }
    let rest = &text[start..];
    rest.find('\n').map_or(rest, |line| &rest[line + 1..])
}

pub fn read_tail(file: &Path) -> Option<String> {
    let bytes = std::fs::read(file).ok()?;
    Some(tail(&String::from_utf8_lossy(&bytes), LOG_TAIL).to_owned())
}

fn encode(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

/// A link that opens a prefilled issue. The summary is cut, never the link, when it gets too long,
/// and the cut points to the saved zip instead.
pub fn issue_url(title: &str, description: &str, summary: &str) -> String {
    let base = format!("{REPO}/issues/new?template=bug.yml&title={}&what={}", encode(title), encode(description));
    let field = |text: &str| format!("{base}&details={}", encode(text));
    let full = field(summary);
    if full.len() <= URL_LIMIT {
        return full;
    }
    let note = "\n\n… cut short to fit in the link. Please attach the report zip you saved with Save report.";
    let mut keep: Vec<&str> = summary.lines().collect();
    while !keep.is_empty() {
        keep.pop();
        let link = field(&format!("{}{note}", keep.join("\n")));
        if link.len() <= URL_LIMIT {
            return link;
        }
    }
    field(note.trim_start())
}

/// A plain zip (stored, no compression), enough for a few small text files.
pub fn zip(files: &[(String, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut central = Vec::new();
    for (name, bytes) in files {
        let crc = crc32fast::hash(bytes);
        let offset = out.len() as u32;
        let header = |signature: u32, central: bool| {
            let mut head = Vec::new();
            head.extend(signature.to_le_bytes());
            if central {
                head.extend(20u16.to_le_bytes());
            }
            head.extend(20u16.to_le_bytes());
            head.extend(0x0800u16.to_le_bytes());
            head.extend(0u16.to_le_bytes());
            head.extend(0u32.to_le_bytes());
            head.extend(crc.to_le_bytes());
            head.extend((bytes.len() as u32).to_le_bytes());
            head.extend((bytes.len() as u32).to_le_bytes());
            head.extend((name.len() as u16).to_le_bytes());
            head.extend(0u16.to_le_bytes());
            if central {
                head.extend([0u8; 8]);
                head.extend(0u32.to_le_bytes());
                head.extend(offset.to_le_bytes());
            }
            head.extend(name.as_bytes());
            head
        };
        out.extend(header(0x0403_4b50, false));
        out.extend(bytes);
        central.extend(header(0x0201_4b50, true));
    }
    let start = out.len() as u32;
    out.extend(&central);
    out.extend(0x0605_4b50u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((files.len() as u16).to_le_bytes());
    out.extend((central.len() as u32).to_le_bytes());
    out.extend(start.to_le_bytes());
    out.extend(0u16.to_le_bytes());
    out
}

/// Only Fit's own GitHub pages, and the SSH Toggle plugin's, open from the app.
pub fn open_link(url: &str) -> Result<()> {
    if !allowed_link(url) {
        return Err("Fit only opens its own GitHub pages.".into());
    }
    #[cfg(not(windows))]
    return std::process::Command::new(if cfg!(target_os = "macos") { "open" } else { "xdg-open" }).arg(url).spawn().map(|_| ()).map_err(|error| format!("Could not open the browser: {error}").into());
    #[cfg(windows)]
    std::process::Command::new("rundll32.exe").args(["url.dll,FileProtocolHandler", url]).spawn().map(|_| ()).map_err(|error| format!("Could not open the browser: {error}").into())
}

fn allowed_link(url: &str) -> bool {
    url.starts_with(&format!("{REPO}/")) || url == SSH_TOGGLE || url.starts_with(&format!("{SSH_TOGGLE}/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_fit_and_ssh_toggle_links_are_allowed() {
        assert!(allowed_link("https://github.com/eduvhc/decky-ssh-toggle"));
        assert!(allowed_link("https://github.com/eduvhc/decky-ssh-toggle/releases"));
        assert!(allowed_link("https://github.com/eduvhc/fit-steam-importer/blob/main/docs/steam-deck.md"));
        assert!(!allowed_link("https://github.com/eduvhc/decky-ssh-toggle-evil"));
        assert!(!allowed_link("https://github.com/eduvhc/decky-ssh-toggle.evil.com/x"));
        assert!(!allowed_link("https://example.com/"));
    }

    const SAMPLE: &str = "Connecting to deck@192.168.1.42 port 22\n\
        Steam ID 76561198012345678 · C:\\Users\\Alice\\AppData\\Local\\fit\\debug.log\n\
        shortcuts at D:\\Steam\\userdata\\87654321\\config\\shortcuts.vdf\n\
        signed in as alice.smith@example.com with password=hunter2 token: ghp_abcdefghijklmnopqrstuvwxyz0123456789AB\n\
        Authorization: Bearer abc.def.ghi-1234567890\n\
        /home/alice/.ssh/id_ed25519 ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIGq3examplekeymaterial0123 alice@pc\n\
        Deck name ALICE-DECK, PC ALICE-PC, fe80::1c2b:3a4d:5e6f:7081%12\n\
        Version 1.0.0 on Windows 10.0.26300, 3 games, 14 updates at 12:34:56\n\
        https://github.com/eduvhc/fit-steam-importer/releases/latest/download/latest.json\n\
        password saved in Windows Credential Manager";

    #[test]
    fn redaction_strips_ips_steam_ids_user_paths_emails_and_credentials() {
        let words = vec!["Alice".to_owned(), "ALICE-PC".to_owned(), "ALICE-DECK".to_owned(), "87654321".to_owned()];
        let out = redact(SAMPLE, &words);
        for secret in [
            "192.168.1.42",
            "76561198012345678",
            "Alice",
            "alice",
            "87654321",
            "alice.smith@example.com",
            "hunter2",
            "ghp_abcdefghijklmnopqrstuvwxyz",
            "abc.def.ghi",
            "AAAAC3NzaC1lZDI1NTE5",
            "ALICE-PC",
            "ALICE-DECK",
            "fe80::1c2b",
        ] {
            assert!(!out.contains(secret), "{secret} survived:\n{out}");
        }
        for kept in [
            "Version 1.0.0",
            "Windows 10.0.26300",
            "3 games, 14 updates",
            "12:34:56",
            "releases/latest/download/latest.json",
            "password saved in Windows",
            "port 22",
            "shortcuts.vdf",
            "debug.log",
            "<ip>",
            "<steam-id>",
            "<email>",
            "<secret>",
        ] {
            assert!(out.contains(kept), "{kept} was lost:\n{out}");
        }
    }

    #[test]
    fn redaction_strips_a_private_key_block() {
        let out = redact("before\n-----BEGIN OPENSSH PRIVATE KEY-----\nb3BlbnNzaC1rZXktdjEAAAAA\n-----END OPENSSH PRIVATE KEY-----\nafter", &[]);
        assert_eq!(out, "before\n<private key>\nafter");
    }

    #[test]
    fn short_or_common_words_are_not_treated_as_private() {
        let settings = crate::settings::Settings { deck_user: "deck".into(), deck_host: "steamdeck.local".into(), ..Default::default() };
        let words = private_words(&settings, None, None);
        assert!(!words.iter().any(|word| word == "deck" || word == "steamdeck.local"));
        assert_eq!(redact("Steam Deck sync", &["de".into()]), "Steam Deck sync");
    }

    #[test]
    fn a_long_summary_is_cut_to_fit_the_link_and_points_to_the_zip() {
        let summary = (0..2000).fold(String::new(), |mut text, line| {
            text += &format!("line {line} of the log\n");
            text
        });
        let url = issue_url("Deck sync fails", "It stops at Connecting.", &summary);
        assert!(url.len() <= URL_LIMIT, "{}", url.len());
        assert!(url.starts_with("https://github.com/eduvhc/fit-steam-importer/issues/new?template=bug.yml"));
        assert!(url.contains("title=Deck+sync+fails") && url.contains("what=It+stops+at+Connecting."));
        assert!(url.contains("attach+the+report+zip"));
        assert!(url.contains("line+0+of+the+log"));
        let short = issue_url("t", "d", "small");
        assert!(short.ends_with("details=small"));
    }

    #[test]
    fn the_zip_lists_every_file_with_its_crc() {
        let files = vec![("report.txt".to_owned(), b"hello".to_vec()), ("debug.log".to_owned(), b"world!".to_vec())];
        let bytes = zip(&files);
        assert_eq!(&bytes[..4], b"PK\x03\x04");
        assert!(bytes.windows(10).any(|window| window == b"report.txt"));
        let end = bytes.len() - 22;
        assert_eq!(&bytes[end..end + 4], b"PK\x05\x06");
        assert_eq!(u16::from_le_bytes([bytes[end + 10], bytes[end + 11]]), 2);
        assert!(bytes.windows(4).any(|window| window == crc32fast::hash(b"hello").to_le_bytes()));
    }

    #[test]
    fn only_fits_own_pages_open() {
        assert!(open_link("https://example.com/").is_err());
        assert!(open_link("https://github.com/someone-else/repo").is_err());
    }

    #[test]
    fn tail_starts_at_a_whole_line() {
        assert_eq!(tail("one\ntwo\nthree\n", 8), "three\n");
        assert_eq!(tail("short", 100), "short");
    }
}
