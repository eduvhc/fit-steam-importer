use fit::{Game, Snapshot, activity::Activity, live::*};
use serde_json::json;
use std::{
    fs,
    net::TcpListener,
    path::PathBuf,
    time::{Duration, Instant},
};

fn game(name: &str) -> Game {
    let target = PathBuf::from(format!("D:/Games/{name}/{name}.exe"));
    Game { folder: target.parent().unwrap().to_owned(), target, ..Game::review(name.into(), String::new()) }
}

fn entry(message: &str) -> Activity {
    Activity { time: 1, kind: "ok".into(), game: None, name: None, message: message.into(), detail: String::new(), area: String::new() }
}

fn primed(view: &mut Snapshot) -> Differ {
    let mut differ = Differ::default();
    differ.prime(view);
    differ
}

#[test]
fn an_unchanged_view_sends_nothing() {
    let mut view = Snapshot { games: vec![game("A"), game("B")], ..Snapshot::default() };
    let mut differ = primed(&mut view);
    assert!(differ.diff(&view).is_empty());
}

#[test]
fn a_changed_game_is_sent_alone() {
    let mut view = Snapshot { games: vec![game("A"), game("B")], ..Snapshot::default() };
    let mut differ = primed(&mut view);
    view.games[1].status = "In Steam".into();
    let delta = differ.diff(&view);
    assert_eq!(delta.upsert.len(), 1);
    assert_eq!(delta.upsert[0].name, "B");
    assert!(delta.remove.is_empty() && delta.order.is_none() && delta.status.is_none());
    assert!(delta.seq > view.seq);
    assert!(differ.diff(&view).is_empty());
}

#[test]
fn added_and_removed_games_carry_the_new_order() {
    let mut view = Snapshot { games: vec![game("A"), game("B")], ..Snapshot::default() };
    let mut differ = primed(&mut view);
    view.games = vec![game("C"), game("A")];
    let delta = differ.diff(&view);
    assert_eq!(delta.upsert.iter().map(|game| game.name.as_str()).collect::<Vec<_>>(), ["C"]);
    assert_eq!(delta.remove, [game("B").key()]);
    assert_eq!(delta.order.unwrap(), [game("C").key(), game("A").key()]);
}

#[test]
fn status_progress_and_deck_reachability_are_sent_as_status() {
    let mut view = Snapshot::default();
    let mut differ = primed(&mut view);
    view.busy = true;
    view.deck_online = Some(true);
    let status = differ.diff(&view).status.unwrap();
    assert!(status.busy);
    assert_eq!(serde_json::to_value(&status).unwrap()["deckOnline"], json!(true));
}

#[test]
fn new_activity_is_appended_and_a_cleared_log_is_reset() {
    let mut view = Snapshot { log: vec![entry("one"), entry("two")], ..Snapshot::default() };
    let mut differ = primed(&mut view);
    view.log.push(entry("three"));
    view.log.remove(0);
    let delta = differ.diff(&view);
    assert_eq!(delta.append.iter().map(|item| item.message.as_str()).collect::<Vec<_>>(), ["three"]);
    assert!(delta.reset.is_none());
    view.log = vec![entry("fresh")];
    let delta = differ.diff(&view);
    assert_eq!(delta.reset.unwrap().len(), 1);
    assert_eq!(delta.append, [] as [fit::activity::Activity; 0]);
}

#[test]
fn the_watch_waits_for_a_quiet_change() {
    let start = Instant::now();
    let mut watch = Watch::new(Duration::from_millis(1500));
    assert!(!watch.observe(1, start));
    assert!(!watch.observe(1, start + Duration::from_secs(1)));
    assert!(!watch.observe(2, start + Duration::from_secs(2)));
    assert!(!watch.observe(3, start + Duration::from_secs(3)));
    assert!(!watch.observe(3, start + Duration::from_millis(4000)));
    assert!(watch.observe(3, start + Duration::from_millis(4600)));
    assert!(!watch.observe(3, start + Duration::from_secs(6)));
}

#[test]
fn a_new_game_folder_changes_the_folder_print() {
    let root = tempfile::tempdir().unwrap();
    fs::create_dir(root.path().join("Alpha")).unwrap();
    fs::write(root.path().join("Alpha/alpha.exe"), b"MZ").unwrap();
    let vdf = root.path().join("shortcuts.vdf");
    fs::write(&vdf, b"one").unwrap();
    let files = [vdf.clone()];
    let first = folder_print(root.path(), &files);
    assert_eq!(first, folder_print(root.path(), &files));
    fs::create_dir(root.path().join("Beta")).unwrap();
    fs::write(root.path().join("Beta/beta.exe"), b"MZ").unwrap();
    let second = folder_print(root.path(), &files);
    assert_ne!(first, second);
    fs::write(&vdf, b"longer").unwrap();
    assert_ne!(second, folder_print(root.path(), &files));
}

#[test]
fn vibepollo_app_changes_change_the_apps_print() {
    let before = json!({ "apps": [{ "name": "A", "uuid": "1" }] });
    let renamed = json!({ "apps": [{ "name": "B", "uuid": "1" }] });
    let mut watch = Watch::new(Duration::ZERO);
    let now = Instant::now();
    assert!(!watch.observe(apps_print(&before), now));
    assert!(!watch.observe(apps_print(&before), now));
    assert!(watch.observe(apps_print(&renamed), now));
}

#[test]
fn the_deck_probe_sees_an_open_port_and_backs_off_when_offline() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    assert!(reachable("127.0.0.1", port, Duration::from_millis(500)));
    drop(listener);
    assert!(!reachable("", 22, Duration::from_millis(100)));
    let now = Instant::now();
    let mut probe = Probe::default();
    assert!(probe.due(now));
    assert!(probe.record(false, now));
    assert_eq!(probe.delay(), DECK_EVERY);
    assert!(!probe.record(false, now));
    assert_eq!(probe.delay(), DECK_EVERY * 2);
    for _ in 0..5 {
        probe.record(false, now);
    }
    assert_eq!(probe.delay(), DECK_LONGEST);
    assert!(!probe.due(now));
    assert!(!probe.record(true, now), "one good answer after offline is not believed yet");
    assert!(probe.due(now + fit::live::CONFIRM));
    assert!(probe.record(true, now), "the second one is");
    assert_eq!(probe.delay(), DECK_EVERY);
}

#[test]
fn auto_sync_waits_for_the_deck_to_come_online_after_start() {
    let mut auto = AutoSync::default();
    assert!(!auto.observe(true, true), "the first check after Fit starts never syncs");
    assert!(!auto.observe(true, false));
    assert!(!auto.observe(false, true));
    assert!(auto.observe(true, true), "coming back online syncs");
    auto.deferred = true;
    assert!(auto.observe(true, false), "a deferred update is tried again while online");
    assert!(!auto.observe(false, true));
    assert!(!auto.deferred, "going offline drops the deferral");
}

#[test]
fn pending_deck_changes_count_adds_and_removals() {
    let mut streamed = game("A");
    streamed.vibepollo = Some("added");
    let mut synced = game("B");
    synced.vibepollo = Some("added");
    synced.deck = true;
    let mut gone = game("C");
    gone.deck = true;
    let mut excluded = game("D");
    excluded.vibepollo = Some("added");
    excluded.deck_excluded = true;
    assert_eq!(pending_deck_changes(&[streamed, synced.clone(), gone, excluded]), 2);
    assert_eq!(pending_deck_changes(&[synced]), 0);
}

#[test]
fn a_game_the_skip_rules_keep_off_the_deck_is_not_a_pending_change_after_a_sync() {
    let mut synced = game("Portal");
    synced.vibepollo = Some("synced");
    let mut skipped = game("OBS");
    skipped.vibepollo = Some("synced");
    let mut running = fit::Running { deck: [synced.key()].into(), deck_skipped: [skipped.key()].into(), ..Default::default() };
    running.view.games = vec![synced, skipped];
    let shown = view(&running);
    assert!(shown.games[1].deck_excluded, "skipped by the Deck rules, so shown as excluded");
    assert_eq!(pending_deck_changes(&shown.games), 0, "nothing waits right after a sync");
}
#[test]
fn auto_sync_follows_the_setting_and_the_test_switch() {
    let mut settings = fit::settings::Settings { deck_enabled: true, deck_auto_sync: true, ..Default::default() };
    assert!(auto_sync_allowed(&settings));
    settings.deck_auto_sync = false;
    assert!(!auto_sync_allowed(&settings));
    assert!(fit::settings::Settings::default().deck_auto_sync, "on by default");
}

#[test]
fn the_fake_deck_reports_a_running_game() {
    use fit::{fakes::FakeDeck, system::Deck};
    let fake = FakeDeck::signed_in("4242", "GAMING-PC");
    let files = fake.connect("deck", "steamdeck").unwrap();
    assert!(!fit::deck::game_running(files.as_ref()).unwrap());
    fake.run_game(true);
    assert!(fit::deck::game_running(files.as_ref()).unwrap());
}

#[test]
fn a_rescan_shows_the_old_list_until_it_ends_and_then_sends_only_changes() {
    let mut running = fit::Running { view: Snapshot { games: vec![game("A"), game("B")], ..Snapshot::default() }, ..Default::default() };
    let mut differ = primed(&mut view(&running));
    running.held = Some(std::mem::take(&mut running.view.games));
    running.view.games.push(game("A"));
    assert!(differ.diff(&view(&running)).is_empty(), "a scan in progress sends nothing");
    running.view.games.push(Game { status: "In Steam".into(), ..game("B") });
    running.held = None;
    let delta = differ.diff(&view(&running));
    assert_eq!(delta.upsert.iter().map(|game| game.name.as_str()).collect::<Vec<_>>(), ["B"]);
    assert!(delta.remove.is_empty() && delta.order.is_none());
}

#[test]
fn a_flapping_link_never_flips_the_state_and_two_answers_do() {
    use fit::live::Probe;
    let now = std::time::Instant::now();
    let mut probe = Probe::default();
    assert!(probe.record(true, now));
    for _ in 0..5 {
        assert!(!probe.record(false, now));
        assert!(!probe.record(true, now));
    }
    assert_eq!(probe.online, Some(true));
    assert!(!probe.record(false, now));
    assert!(probe.record(false, now));
    assert_eq!(probe.online, Some(false));
}
