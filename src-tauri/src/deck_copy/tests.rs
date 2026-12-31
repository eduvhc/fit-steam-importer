use super::transfer::hex;
use super::*;
use std::io::Read;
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
    let text = format!("{hash}  Content/a b\nc.pak\0{hash}  x.exe\0{hash} *a  b.exe\0junk\0");
    let hashes = parse_hashes(&text);
    assert_eq!(hashes.len(), 3);
    assert_eq!(hashes["a  b.exe"], hash);
    assert_eq!(hashes["Content/a b\nc.pak"], hash);
}

#[test]
fn replacing_a_large_file_needs_room_for_the_new_version_before_rename() {
    let current = Entry { size: BIG, mtime: 100 };
    let local = Manifest::from([("game".into(), current)]);
    let remote = Remote { files: Manifest::from([("game".into(), Entry { mtime: 1, ..current })]), parts: BTreeMap::from([("game".into(), BIG / 4)]) };
    let plan = plan(&local, &remote);
    assert_eq!(plan.grows, BIG - BIG / 4);
    assert!(check_space(&plan, SLACK, "test").is_err());
}
#[test]
fn incomplete_checksums_do_not_delete_good_files() {
    let deck = FakeDeck::new();
    let dir = game_folder();
    send_all(&deck, &dir).unwrap();
    deck.files.borrow_mut().remove("Hades/Hades.exe");
    assert!(verify(&deck, &dir, "Hades", &["Content/a.pak".into(), "Hades.exe".into()], &Hashes::new()).is_err());
    assert!(deck.files.borrow().contains_key("Hades/Content/a.pak"));
}
#[test]
fn interrupted_batch_rechecks_files_even_if_others_are_missing() {
    let deck = FakeDeck::new();
    let dir = game_folder();
    send_all(&deck, &dir).unwrap();
    deck.files.borrow_mut().remove("Hades/Hades.exe");
    deck.files.borrow_mut().get_mut("Hades/Content/a.pak").unwrap().0[0] ^= 1;
    let rels = retained(&local(&dir).unwrap(), &deck.remote("Hades"));
    assert_eq!(verify(&deck, &dir, "Hades", &rels, &Hashes::new()).unwrap(), ["Content/a.pak"]);
    assert_eq!(send_all(&deck, &dir).unwrap(), 5300);
    assert!(matches(&deck, &dir));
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
    assert_eq!(folder_name(Path::new("D:/Games/Hades II")).unwrap(), "Hades II");
    assert!(folder_name(Path::new("")).is_err());
}
