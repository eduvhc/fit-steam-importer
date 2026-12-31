use fit::{
    Backend, Game, Running, Shared, bulk, collections, covers, deck,
    fakes::{FakeDeck, FakeProcesses, FakeVault, FakeVibepollo, FakeWeb, FixedSteam},
    history::History,
    steam::Steam,
    system::Request,
    vibepollo,
};
use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use serde_json::{Value, json};
use std::{
    fs,
    io::Cursor,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

const ACCOUNT: u32 = 1234;
const BETA_ID: u32 = 2_712_847_316;

fn fixture(name: &str) -> Vec<u8> {
    fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests").join("fixtures").join(name)).expect("fixture")
}

fn rebase(bytes: &[u8], root: &Path) -> Vec<u8> {
    let from = br"C:\FIXTURE";
    let to = root.to_string_lossy().into_owned().into_bytes();
    let mut out = Vec::with_capacity(bytes.len() + 256);
    let mut index = 0;
    while index < bytes.len() {
        if bytes[index..].starts_with(from) {
            out.extend_from_slice(&to);
            index += from.len();
        } else {
            out.push(if bytes[index] == b'\\' { std::path::MAIN_SEPARATOR as u8 } else { bytes[index] });
            index += 1;
        }
    }
    out
}

fn picture(width: u32, height: u32) -> Vec<u8> {
    let image = RgbaImage::from_fn(width, height, |x, y| Rgba([(x % 256) as u8, (y % 256) as u8, ((x * y) % 256) as u8, 255]));
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image).write_to(&mut bytes, ImageFormat::Png).expect("png");
    bytes.into_inner()
}

fn flat(width: u32, height: u32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(RgbaImage::from_pixel(width, height, Rgba([75, 75, 75, 255]))).write_to(&mut bytes, ImageFormat::Png).expect("png");
    bytes.into_inner()
}

struct World {
    _temp: tempfile::TempDir,
    games: PathBuf,
    steam: PathBuf,
    data: PathBuf,
    processes: Arc<FakeProcesses>,
    web: Arc<FakeWeb>,
    vibepollo: FakeVibepollo,
    deck: FakeDeck,
    backend: Backend,
    state: Shared,
}

impl World {
    fn new(processes: FakeProcesses) -> Self {
        let temp = tempfile::tempdir().expect("temp dir");
        let base = temp.path().canonicalize().expect("canonical");
        let base = PathBuf::from(base.to_string_lossy().trim_start_matches(r"\\?\"));
        let games = base.join("Games");
        let steam = base.join("Steam");
        let data = base.join("data");
        for folder in ["Alpha Game", "Beta Game", "_covers", "Tool"] {
            fs::create_dir_all(games.join(folder)).expect("game folder");
        }
        fs::write(games.join("Alpha Game").join("Alpha.exe"), b"MZ alpha").expect("exe");
        fs::write(games.join("Beta Game").join("Beta.exe"), b"MZ beta").expect("exe");
        fs::write(games.join("Tool").join("Cargo.toml"), b"[package]").expect("project");
        fs::write(games.join("Tool").join("tool.exe"), b"MZ").expect("exe");
        let config = steam.join("userdata").join(ACCOUNT.to_string()).join("config");
        fs::create_dir_all(config.join("grid")).expect("grid");
        fs::write(config.join("shortcuts.vdf"), rebase(&fixture("shortcuts.vdf"), &games)).expect("vdf");
        fs::create_dir_all(steam.join("steamapps")).expect("steamapps");
        fs::write(
            steam.join("steamapps").join("appmanifest_400.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\t\"400\"\n\t\"name\"\t\t\"Portal\"\n\t\"StateFlags\"\t\t\"4\"\n\t\"installdir\"\t\t\"Portal\"\n}\n",
        )
        .expect("manifest");
        fs::create_dir_all(&data).expect("data");
        let portal_cover = data.join("portal.png");
        fs::write(&portal_cover, picture(600, 900)).expect("cover");

        let web = Arc::new(FakeWeb::default());
        web.json("storesearch/?term=Alpha Game&", &json!({"items": [{"type": "app", "id": 111, "name": "Alpha Game"}]}));
        web.json(
            "GetItems/v1/?input_json={\"context\":{\"country_code\":\"US\",\"language\":\"english\"},\"data_request\":{\"include_assets\":true},\"ids\":[{\"appid\":111}]}",
            &json!({"response": {"store_items": [{"appid": 111, "type": 0, "assets": {}}]}}),
        );
        web.route("store_item_assets/steam/apps/111/library_600x900.jpg", 200, picture(600, 900));
        web.route("store_item_assets/steam/apps/111/header.jpg", 200, picture(920, 430));

        let vibepollo = FakeVibepollo::with(
            vec![
                json!({"name": "Desktop", "uuid": "D", "image-path": "desktop.png"}),
                json!({"name": "Portal", "uuid": "P", "steam-id": "400", "steam-managed": "auto", "cmd": "cmd /c start \"\" steam://rungameid/400", "image-path": portal_cover.to_string_lossy()}),
            ],
            vec![
                json!({"uuid": "TV", "name": "TV Sony Bravia", "connected": true, "last_seen": 1_765_000_000, "perm": 117_448_448, "display_mode": "", "allow_client_commands": true, "extra": {"keep": true}}),
                json!({"uuid": "DECK", "name": "Steam Deck OLED", "connected": false, "last_seen": 1_764_000_000, "perm": 119_480_064, "display_mode": "1280x800x90", "allow_client_commands": false}),
            ],
        );
        let deck = FakeDeck::signed_in("5555", "GAMING-PC");
        deck.files.lock().expect("deck").insert(".local/share/Steam/userdata/5555/config/shortcuts.vdf".into(), fixture("shortcuts.vdf"));
        let processes = Arc::new(processes);
        let backend = Backend {
            steam: Arc::new(FixedSteam { root: steam.clone(), account: ACCOUNT, processes: processes.clone() }),
            web: web.clone(),
            vault: Arc::new(FakeVault::default()),
            vibepollo: Arc::new(vibepollo.clone()),
            deck: Arc::new(deck.clone()),
            apps_json: data.join("missing-apps.json"),
            read_only: false,
        };
        let state: Shared = Arc::new(Mutex::new(Running { data_dir: Some(data.clone()), ..Running::default() }));
        Self { _temp: temp, games, steam, data, processes, web, vibepollo, deck, backend, state }
    }

    fn shortcuts(&self) -> PathBuf {
        self.steam.join("userdata").join(ACCOUNT.to_string()).join("config").join("shortcuts.vdf")
    }

    fn history(&self) -> PathBuf {
        self.data.join("launch-tests.json")
    }

    fn scan(&self) -> Vec<Game> {
        assert_eq!(fit::run_job(&self.backend, self.games.clone(), "scan", false, None, self.history(), &self.state), Ok(0));
        self.games_now()
    }

    fn games_now(&self) -> Vec<Game> {
        self.state.lock().expect("state").view.games.clone()
    }

    fn steam_now(&self) -> Steam {
        Steam::at(self.steam.clone(), ACCOUNT, self.processes.clone())
    }

    fn events(&self) -> Vec<String> {
        self.state.lock().expect("state").view.log.iter().map(|entry| format!("{} {}", entry.kind, entry.message)).collect()
    }
}

fn find<'a>(games: &'a [Game], name: &str) -> &'a Game {
    games.iter().find(|game| game.name == name).unwrap_or_else(|| panic!("{name} missing from {:?}", games.iter().map(|game| &game.name).collect::<Vec<_>>()))
}

#[test]
fn vdf_round_trip_is_byte_for_byte() {
    for name in ["shortcuts.vdf", "shortcuts-empty.vdf"] {
        let bytes = fixture(name);
        let parsed = deck::parse_shortcuts(&bytes).expect("parse");
        assert_eq!(deck::write_shortcuts(&parsed), bytes, "{name} changed after a parse and write");
    }
    let world = World::new(FakeProcesses::default());
    let rows = world.steam_now().installed().expect("installed");
    assert_eq!(rows.len(), 2);
    assert_eq!((rows[0].name.as_str(), rows[0].id, rows[0].options.as_str()), ("Beta Game", BETA_ID, "-windowed"));
    assert_eq!(rows[0].target, world.games.join("Beta Game").join("Beta.exe"));
    assert_eq!(rows[1].name, "Étoile ★");
}

#[test]
fn adding_then_removing_a_shortcut_restores_the_file_exactly() {
    let world = World::new(FakeProcesses::default());
    let original = fs::read(world.shortcuts()).expect("vdf");
    let steam = world.steam_now();
    let target = world.games.join("Alpha Game").join("Alpha.exe");
    let mut game = Game::new("Alpha Game".into(), target, world.games.join("Alpha Game"), 111, vec!["-dx12".into()]);
    let added = steam.commit(&[(game.clone(), Vec::new())]).expect("commit");
    assert_eq!(added, ["Alpha Game"]);
    assert_eq!(steam.installed().expect("installed").len(), 3);
    assert!(world.shortcuts().with_file_name("shortcuts.vdf.pre-fit-import.bak").is_file());
    game.shortcut_id = Some(fit::steam::shortcut_id(&game));
    steam.remove_shortcut(&game).expect("remove");
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), original);
}

#[test]
fn shortcuts_are_never_written_while_steam_runs() {
    let world = World::new(FakeProcesses::with_running(&["steam.exe"]));
    let original = fs::read(world.shortcuts()).expect("vdf");
    let steam = world.steam_now();
    let game = Game::new("Alpha Game".into(), world.games.join("Alpha Game").join("Alpha.exe"), world.games.join("Alpha Game"), 111, Vec::new());
    let error = steam.commit(&[(game, Vec::new())]).expect_err("must refuse");
    assert!(error.contains("Steam"), "{error}");
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), original);
    assert_eq!(world.processes.started(), [] as [std::string::String; 0]);
}

#[test]
fn scan_finds_new_existing_and_library_games_without_changing_anything() {
    let world = World::new(FakeProcesses::default());
    let before = fs::read(world.shortcuts()).expect("vdf");
    let games = world.scan();
    let alpha = find(&games, "Alpha Game");
    assert_eq!((alpha.status.as_str(), alpha.store_id, alpha.shortcut_id), ("Ready to test", Some(111), None));
    assert!(alpha.cover.is_some());
    let beta = find(&games, "Beta Game");
    assert_eq!((beta.status.as_str(), beta.shortcut_id), ("In Steam", Some(BETA_ID)));
    let portal = find(&games, "Portal");
    assert_eq!((portal.status.as_str(), portal.app_id, portal.vibepollo), ("Steam game", Some(400), Some(vibepollo::SYNCED)));
    assert!(!games.iter().any(|game| game.name == "Tool" || game.name.starts_with('_')));
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), before);
    assert!(world.vibepollo.writes().is_empty(), "{:?}", world.vibepollo.writes());
    assert_eq!(world.processes.started(), [] as [std::string::String; 0]);
    assert!(world.web.requests().iter().any(|url| url.contains("storesearch/?term=Alpha Game")));
    let log = fs::read_to_string(world.data.join("debug.log")).expect("debug log");
    assert!(log.contains("Steam library · 1 installed game(s)") && log.contains("1 to test, 0 ready to add, 1 in Steam"), "{log}");
}

#[test]
fn add_to_both_writes_the_shortcut_artwork_and_vibepollo_tile() {
    let world = World::new(FakeProcesses::default());
    let games = world.scan();
    let alpha = find(&games, "Alpha Game").clone();
    History::load(&world.history()).expect("history").remember(&alpha).expect("remember");
    let plan = bulk::plan(&games, &[alpha.key()], true, bulk::Target::Both);
    assert_eq!((plan.steam.len(), plan.vibepollo.len()), (1, 1));
    let failed = fit::apply_plan(&world.backend, &world.games, &plan, true, false, &world.history(), &world.state);
    assert!(!failed, "{:?}", world.events());

    let rows = world.steam_now().installed().expect("installed");
    let id = fit::steam::shortcut_id(&alpha);
    assert!(rows.iter().any(|row| row.name == "Alpha Game" && row.id == id));
    let grid = world.shortcuts().with_file_name("grid");
    assert!(grid.join(format!("{id}p.png")).is_file() && grid.join(format!("{id}.png")).is_file());

    let apps = world.vibepollo.apps();
    let tile = apps.iter().find(|app| app["name"] == "Alpha Game").expect("tile");
    assert_eq!(tile["cmd"], format!("\"{}\"", alpha.target.display()));
    let cover = PathBuf::from(tile["image-path"].as_str().expect("image"));
    assert_eq!(cover, world.games.join("_covers").join("Alpha Game.png"));
    covers::check_png(&fs::read(&cover).expect("cover")).expect("valid cover");
    assert_eq!(world.vibepollo.writes(), ["POST /api/apps"]);

    assert_eq!(find(&world.games_now(), "Alpha Game").status, "In Steam");
    let events = world.events();
    assert!(events.contains(&"steam-added Added to Steam".to_owned()) && events.contains(&"vibepollo-added Added to Vibepollo".to_owned()), "{events:?}");
    assert_eq!(world.processes.started(), [] as [std::string::String; 0]);
}

#[test]
fn import_waits_for_steam_to_close_unless_restart_is_allowed() {
    let world = World::new(FakeProcesses::default());
    let games = world.scan();
    let alpha = find(&games, "Alpha Game").clone();
    History::load(&world.history()).expect("history").remember(&alpha).expect("remember");
    world.processes.running.lock().expect("running").insert("steam.exe".into());
    let before = fs::read(world.shortcuts()).expect("vdf");
    let refused = fit::run_job(&world.backend, world.games.clone(), "import", false, Some(&[alpha.key()]), world.history(), &world.state);
    assert!(refused.expect_err("refused").starts_with("Exit Steam first"));
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), before);
    assert_eq!(fit::run_job(&world.backend, world.games.clone(), "import", true, Some(&[alpha.key()]), world.history(), &world.state), Ok(0));
    assert_eq!(world.processes.started(), ["steam.exe -shutdown", "steam.exe"]);
    assert_eq!(world.steam_now().installed().expect("installed").len(), 3);
}

#[test]
fn cover_checks_reject_placeholders_and_repair_fit_covers() {
    assert!(covers::inspect(&flat(600, 900)).is_err());
    assert!(covers::inspect(&picture(600, 900)).is_ok());
    let world = World::new(FakeProcesses::default());
    let grey = world.data.join("grey.png");
    fs::write(&grey, flat(600, 900)).expect("grey");
    let landscape = world.games.join("_covers").join("Wide.png");
    fs::write(&landscape, picture(920, 430)).expect("wide");
    let apps = json!({"apps": [
        {"name": "Battlefield 6", "steam-id": "2807960", "steam-managed": "auto", "image-path": grey.to_string_lossy()},
        {"name": "Fine", "steam-id": "3", "steam-managed": "auto", "image-path": world.data.join("portal.png").to_string_lossy()},
        {"name": "Wide", "uuid": "W", "image-path": landscape.to_string_lossy()}
    ]});
    let problems: Vec<u32> = vibepollo::cover_problems(&apps).into_iter().map(|(id, _)| id).collect();
    assert_eq!(problems, [2_807_960]);

    let mut fake = FakeVibepollo::with(vec![apps["apps"][2].clone()], Vec::new());
    let steam = world.steam_now();
    let remaining = vibepollo::repair_covers(&mut fake, &world.games, &steam, &world.backend.catalog(), &[], false, &world.state).expect("repair");
    assert_eq!(remaining, [] as [(u32, std::string::String); 0]);
    let (_, shape) = covers::inspect(&fs::read(&landscape).expect("cover")).expect("valid");
    assert_eq!(shape, covers::Shape::Portrait);
    assert_eq!(fake.writes(), ["POST /api/apps"]);
    assert!(world.events().iter().any(|event| event == "cover Cover fixed"));
}

fn facts(key: &str, steam: bool, tags: &[&str]) -> collections::Facts {
    collections::Facts { key: key.into(), steam, kind: "game".into(), tags: tags.iter().map(|tag| (*tag).to_owned()).collect(), ..collections::Facts::default() }
}

#[test]
fn old_dynamic_collections_become_manual_and_keep_users_steam_collections() {
    let all = [facts("app:1", true, &["FPS", "Shooter"]), facts("app:2", true, &["RPG"]), facts(r"D:\Games\X\x.exe", false, &["FPS"])];
    let chip = |field: &str, value: &str, negate| collections::Chip { field: field.into(), value: value.into(), negate };
    let mut store = collections::sanitize(collections::Store {
        collections: vec![
            collections::Collection {
                name: "  Shooters on Steam ".into(),
                dynamic: true,
                rule: collections::Rule { mode: "all".into(), chips: vec![chip("tag", "FPS", false), chip("kind", "steam", false)] },
                ..Default::default()
            },
            collections::Collection {
                name: "Not RPG".into(),
                dynamic: true,
                rule: collections::Rule { mode: "bogus".into(), chips: vec![chip("tag", "RPG", true), chip("nope", "x", false)] },
                ..Default::default()
            },
            collections::Collection { name: "Picked".into(), games: vec!["app:2".into(), "app:2".into(), "gone".into()], ..Default::default() },
            collections::Collection { name: "   ".into(), ..Default::default() },
        ],
        ..Default::default()
    });
    assert_eq!(store.collections.len(), 3);
    assert_eq!(store.collections[0].name, "Shooters on Steam");
    assert!(store.collections.iter().all(|collection| collection.id.starts_with("fit-c-")));
    assert_eq!(collections::members(&store.collections[0], &all), [] as [std::string::String; 0]);
    assert!(collections::migrate_dynamic(&mut store, &all));
    assert_eq!(collections::members(&store.collections[0], &all), ["app:1"]);
    assert_eq!(collections::members(&store.collections[1], &all), ["app:1", r"D:\Games\X\x.exe"]);
    assert_eq!(collections::members(&store.collections[2], &all), ["app:2"]);

    let dir = tempfile::tempdir().expect("temp");
    let file = dir.path().join("collections.json");
    collections::save(&file, &store).expect("save");
    assert_eq!(collections::load::<collections::Store>(&file), store);

    let existing = json!([["user-collections.mine", {"key": "user-collections.mine", "value": "{\"id\":\"mine\",\"name\":\"Mine\",\"added\":[7]}", "version": "4"}]]).to_string();
    let (text, version) = deck::collections(&existing, &[(&store.collections[0].id, "Shooters on Steam", vec![1])], 100, 2).expect("collections");
    assert_eq!(version, 5);
    let list: Vec<Value> = serde_json::from_str(&text).expect("json");
    assert!(list.iter().any(|item| item[0] == "user-collections.mine"));
    assert!(list.iter().any(|item| item[0] == format!("user-collections.{}", store.collections[0].id)));
}

#[test]
fn deck_sync_plan_previews_then_writes_only_fit_shortcuts() {
    let world = World::new(FakeProcesses::default());
    let mut games = world.scan();
    let alpha = find(&games, "Alpha Game").clone();
    world.vibepollo.server.lock().expect("server").apps.push(json!({"name": "Alpha Game", "uuid": "A", "cmd": format!("\"{}\"", alpha.target.display())}));
    games = world.scan();
    let store = collections::Store {
        collections: vec![collections::Collection {
            id: "fit-c-steam".into(),
            name: "Steam on PC".into(),
            dynamic: true,
            sync_deck: true,
            rule: collections::Rule { mode: "all".into(), chips: vec![collections::Chip { field: "kind".into(), value: "steam".into(), negate: false }] },
            ..Default::default()
        }],
        ..Default::default()
    };
    collections::save(&world.data.join("collections.json"), &store).expect("collections");

    let plan = fit::deck_plan(&world.backend, &games, &world.games, Some(world.data.as_path()), false, |_, _, _| {}).expect("plan");
    let titles: Vec<&str> = plan.wanted.iter().map(|item| item.title.as_str()).collect();
    assert_eq!(titles, ["Portal", "Alpha Game"]);
    assert_eq!(plan.wanted.iter().map(|item| item.steam).collect::<Vec<_>>(), [true, false]);
    assert_eq!(plan.config.extra, [("fit-c-steam".to_owned(), "Steam on PC".to_owned(), vec!["Portal".to_owned()])]);

    let preview = deck::preview(&world.deck, &plan.wanted, &plan.config).expect("preview");
    assert_eq!((preview.user.as_str(), preview.host.as_str(), preview.added, preview.updated, preview.removed), ("5555", "GAMING-PC", 2, 0, 0));
    assert!(world.deck.commands().iter().all(|command| command.starts_with("ls -t")), "preview must not change the Deck");

    let report = deck::sync(&world.deck, &plan.wanted, &plan.config, 1_765_000_000).expect("sync");
    assert_eq!((report.added, report.removed), (2, 0));
    let written = world.deck.file(".local/share/Steam/userdata/5555/config/shortcuts.vdf").expect("shortcuts");
    let entries = deck::parse_shortcuts(&written).expect("parse");
    assert_eq!(entries.len(), 4);
    assert_eq!(deck::write_shortcuts(&entries[..2]), fixture("shortcuts.vdf"), "the user's own shortcuts must be kept byte for byte");
    assert_eq!(entries.iter().filter(|fields| deck::owned(fields)).count(), 2);
    let collections_json = String::from_utf8(world.deck.file(".local/share/Steam/userdata/5555/config/cloudstorage/cloud-storage-namespace-1.json").expect("collections")).expect("utf8");
    assert!(collections_json.contains("user-collections.fit-c-steam") && collections_json.contains(&deck::appid("Portal").to_string()));
    assert!(world.deck.file(".local/share/fit-steam-importer/backup/shortcuts.vdf").is_some());
    assert!(world.deck.commands().iter().any(|command| command.contains("pkill -KILL -x steam")));

    let again = deck::preview(&world.deck, &plan.wanted, &plan.config).expect("preview");
    assert_eq!((again.added, again.updated, again.removed), (0, 0, 0));
}

#[test]
fn clients_go_through_the_request_trait_and_keep_unknown_fields() {
    let mut fake = FakeVibepollo::with(Vec::new(), World::new(FakeProcesses::default()).vibepollo.clients());
    let listed = fit::clients::list_with(&mut fake).expect("list");
    assert_eq!(listed.iter().map(|client| client.name.as_str()).collect::<Vec<_>>(), ["TV Sony Bravia", "Steam Deck OLED"]);
    fit::clients::update_with(&mut fake, &fit::clients::Change { uuid: "TV".into(), perm: Some(fit::clients::preset("full").expect("preset")), ..Default::default() }).expect("update");
    let stored = fake.clients();
    assert_eq!(stored[0]["perm"], json!(fit::clients::ALL));
    assert_eq!(stored[0]["extra"], json!({"keep": true}));
    assert_eq!(stored[0]["connected"], json!(true));
    fit::clients::unpair_with(&mut fake, "DECK").expect("unpair");
    assert_eq!(fake.clients().len(), 1);
    assert_eq!(fake.request("GET", "/api/clients/list", None).expect("list")["named_certs"].as_array().map(Vec::len), Some(1));
}

struct Recorder {
    events: Mutex<Vec<fit::steps::Event>>,
    cancel_on: Option<(fit::steps::StepId, fit::steps::Status)>,
    cancel: std::sync::atomic::AtomicBool,
}

impl Recorder {
    fn new(cancel_on: Option<(fit::steps::StepId, fit::steps::Status)>) -> Self {
        Self { events: Mutex::new(Vec::new()), cancel_on, cancel: std::sync::atomic::AtomicBool::new(false) }
    }

    fn steps(&self) -> Vec<(fit::steps::StepId, fit::steps::Status)> {
        self.events
            .lock()
            .expect("events")
            .iter()
            .filter_map(|event| match event {
                fit::steps::Event::Step { step, .. } => Some((step.id, step.status)),
                _ => None,
            })
            .filter(|(_, status)| *status != fit::steps::Status::Running)
            .collect()
    }
}

impl fit::steps::Sink for Recorder {
    fn emit(&self, event: &fit::steps::Event) {
        if let (fit::steps::Event::Step { step, .. }, Some((id, status))) = (event, self.cancel_on)
            && step.id == id
            && step.status == status
        {
            self.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        self.events.lock().expect("events").push(event.clone());
    }
}

fn deck_run(world: &World, recorder: &Recorder) -> fit::steps::Run {
    let mut games = world.scan();
    let alpha = find(&games, "Alpha Game").clone();
    world.vibepollo.server.lock().expect("server").apps.push(json!({"name": "Alpha Game", "uuid": "A", "cmd": format!("\"{}\"", alpha.target.display())}));
    games = world.scan();
    let plan = fit::deck_plan(&world.backend, &games, &world.games, Some(world.data.as_path()), false, |_, _, _| {}).expect("plan");
    let mut tracker = fit::steps::Tracker::new("sync", "deck@test", &fit::steps::StepId::SYNC, recorder, Some(&recorder.cancel));
    let result = deck::connect(&mut tracker, world.backend.deck.as_ref(), "deck", "test").and_then(|files| fit::deck_apply(files.as_ref(), &plan, 1_765_000_000, false, &mut tracker));
    tracker.finish(&result)
}

#[test]
fn deck_sync_emits_every_step_in_order_on_success() {
    use fit::steps::{Event, Status, StepId};
    let world = World::new(FakeProcesses::default());
    let recorder = Recorder::new(None);
    let run = deck_run(&world, &recorder);
    assert_eq!(run.outcome, "done");
    assert_eq!(recorder.steps(), StepId::SYNC.iter().map(|id| (*id, Status::Done)).collect::<Vec<_>>());
    let events = recorder.events.lock().expect("events");
    assert!(matches!(events.first(), Some(Event::Start { run }) if run.steps.iter().all(|step| step.status == Status::Pending)));
    assert!(matches!(events.last(), Some(Event::Finish { run }) if run.outcome == "done"));
    let artwork: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            Event::Step { step, .. } if step.id == StepId::Artwork && step.status == Status::Running && step.done.is_some() => Some((step.done, step.total, step.bytes)),
            _ => None,
        })
        .collect();
    assert_ne!(artwork, [] as [(std::option::Option<usize>, std::option::Option<usize>, std::option::Option<u64>); 0]);
    assert!(artwork.windows(2).all(|pair| pair[0].0 < pair[1].0 && pair[0].2 < pair[1].2));
    assert_eq!(artwork.last().map(|last| last.0), artwork.last().map(|last| last.1));
    let step = |id| run.steps.iter().find(|step| step.id == id).expect("step");
    assert!(step(StepId::Connect).details.iter().any(|line| line.contains("SSH agent")));
    assert!(step(StepId::Read).details.contains(&"Steam user ID: 5555".to_owned()));
    assert!(step(StepId::Read).details.contains(&"Existing shortcuts: 2 (0 from Fit)".to_owned()));
    assert!(step(StepId::Plan).details.contains(&"Add: Portal, Alpha Game".to_owned()), "{:?}", step(StepId::Plan).details);
    assert_eq!(step(StepId::Plan).summary, "2 to add, 0 to update, 0 to remove");
    assert!(step(StepId::Verify).summary.starts_with("2 Fit shortcuts confirmed"));
    assert!(run.steps.iter().all(|step| step.duration_ms.is_some() && step.problem.is_none()));
}

#[test]
fn deck_sync_reports_a_sleeping_deck_in_plain_words() {
    use fit::steps::{Status, StepId};
    let world = World::new(FakeProcesses::default());
    world.deck.fail_with("The Steam Deck is not reachable. Wake it and check the address. (ssh: connect to host steamdeck.local port 22: Connection timed out)");
    let recorder = Recorder::new(None);
    let run = deck_run(&world, &recorder);
    assert_eq!(run.outcome, "failed");
    let mut expected = vec![(StepId::Connect, Status::Failed)];
    expected.extend(StepId::SYNC[1..].iter().map(|id| (*id, Status::Skipped)));
    assert_eq!(recorder.steps(), expected);
    let problem = run.steps[0].problem.clone().expect("problem");
    assert_eq!(problem.title, "Deck asleep or offline");
    assert_eq!(problem.raw, "ssh: connect to host steamdeck.local port 22: Connection timed out");
    assert_eq!(world.deck.commands(), [] as [std::string::String; 0]);
}

#[test]
fn deck_sync_reports_a_locked_ssh_agent() {
    use fit::steps::{Status, StepId};
    let world = World::new(FakeProcesses::default());
    world.deck.fail_with("The SSH agent did not provide a key for the Deck. Unlock Bitwarden and try again. (deck@steamdeck.local: Permission denied (publickey).)");
    let recorder = Recorder::new(None);
    let run = deck_run(&world, &recorder);
    assert_eq!(run.outcome, "failed");
    assert_eq!(recorder.steps()[0], (StepId::Connect, Status::Failed));
    let problem = run.steps[0].problem.clone().expect("problem");
    assert_eq!(problem.title, "SSH key unavailable — unlock Bitwarden");
    assert!(problem.raw.contains("Permission denied (publickey)"));
    assert!(run.steps[1..].iter().all(|step| step.status == Status::Skipped));
}

#[test]
fn deck_sync_cancels_between_steps_and_writes_nothing_after() {
    use fit::steps::{Status, StepId};
    let world = World::new(FakeProcesses::default());
    let recorder = Recorder::new(Some((StepId::Plan, Status::Done)));
    let run = deck_run(&world, &recorder);
    assert_eq!(run.outcome, "cancelled");
    assert_eq!(
        recorder.steps(),
        vec![
            (StepId::Connect, Status::Done),
            (StepId::Read, Status::Done),
            (StepId::Plan, Status::Done),
            (StepId::Artwork, Status::Cancelled),
            (StepId::Shortcuts, Status::Skipped),
            (StepId::Collections, Status::Skipped),
            (StepId::Restart, Status::Skipped),
            (StepId::Verify, Status::Skipped),
        ]
    );
    assert_eq!(world.deck.file(".local/share/Steam/userdata/5555/config/shortcuts.vdf"), Some(fixture("shortcuts.vdf")));
    assert!(!world.deck.paths().iter().any(|path| path.contains("/grid/")));
    assert!(!world.deck.commands().iter().any(|command| command.contains("pkill")));
}

#[test]
fn deck_sync_finishes_once_shortcuts_are_being_written() {
    use fit::steps::{Status, StepId};
    let world = World::new(FakeProcesses::default());
    let recorder = Recorder::new(Some((StepId::Shortcuts, Status::Running)));
    let run = deck_run(&world, &recorder);
    assert_eq!(run.outcome, "done");
    assert!(recorder.cancel.load(std::sync::atomic::Ordering::SeqCst));
    assert!(run.steps.iter().all(|step| step.status == Status::Done));
}

#[test]
fn deck_dry_run_reads_and_plans_but_skips_every_write() {
    use fit::steps::{Status, StepId};
    let world = World::new(FakeProcesses::default());
    let games = world.scan();
    let plan = fit::deck_plan(&world.backend, &games, &world.games, Some(world.data.as_path()), false, |_, _, _| {}).expect("plan");
    let recorder = Recorder::new(None);
    let mut tracker = fit::steps::Tracker::new("sync --dry-run", "deck@test", &StepId::SYNC, &recorder, None);
    let result = deck::connect(&mut tracker, world.backend.deck.as_ref(), "deck", "test").and_then(|files| fit::deck_apply(files.as_ref(), &plan, 0, true, &mut tracker));
    let run = tracker.finish(&result);
    assert_eq!(run.outcome, "done");
    assert_eq!(run.steps.iter().map(|step| step.status).collect::<Vec<_>>(), [&[Status::Done; 3][..], &[Status::Skipped; 5][..]].concat());
    assert!(run.steps[3].summary.starts_with("Dry run: would upload"));
    assert_eq!(world.deck.commands(), ["true", "ls -t \"$HOME\"/.local/share/Steam/userdata/*/config/localconfig.vdf 2>/dev/null | head -1"]);
}

#[test]
fn fixing_one_cover_touches_only_that_game() {
    let world = World::new(FakeProcesses::default());
    let covers = world.games.join("_covers");
    fs::create_dir_all(&covers).expect("covers");
    let mine = covers.join("Mine.png");
    let other = covers.join("Other.png");
    fs::write(&mine, picture(920, 430)).expect("mine");
    fs::write(&other, picture(920, 430)).expect("other");
    let other_before = fs::read(&other).expect("other bytes");
    let apps = vec![
        json!({"name": "Mine", "uuid": "M", "cmd": r"D:\Games\Mine\mine.exe", "image-path": mine.to_string_lossy(), "auto-detach": true}),
        json!({"name": "Other", "uuid": "O", "cmd": r"D:\Games\Other\other.exe", "image-path": other.to_string_lossy()}),
    ];
    let mut fake = FakeVibepollo::with(apps.clone(), Vec::new());
    let game = Game::existing("Mine".into(), PathBuf::from(r"D:\Games\Mine\mine.exe"), None, 77);
    let steam = world.steam_now();
    let remaining = vibepollo::repair_game_cover(&mut fake, &world.games, &steam, &world.backend.catalog(), std::slice::from_ref(&game), &game, &world.state).expect("repair");
    assert_eq!(remaining, [] as [(u32, std::string::String); 0]);
    let (_, shape) = covers::inspect(&fs::read(&mine).expect("mine bytes")).expect("valid");
    assert_eq!(shape, covers::Shape::Portrait);
    assert_eq!(fs::read(&other).expect("other bytes"), other_before, "another game's cover file changed");
    assert_eq!(fake.writes(), ["POST /api/apps"]);
    let after = fake.apps();
    let find_app = |uuid: &str| after.iter().find(|app| app["uuid"] == uuid).cloned().expect("app");
    assert_eq!(find_app("O"), apps[1], "another game's Vibepollo app changed");
    assert_eq!(find_app("M")["auto-detach"], json!(true), "the fixed app lost a field");
    assert_eq!(find_app("M")["image-path"], json!(mine.to_string_lossy().replace('\\', "/")));
    assert!(world.events().iter().any(|event| event == "cover Cover fixed"));
}

#[test]
fn a_healthy_cover_is_left_alone_and_the_capsule_only_fills_a_gap() {
    let world = World::new(FakeProcesses::default());
    let covers = world.games.join("_covers");
    fs::create_dir_all(&covers).expect("covers");
    let mine = covers.join("Mine.png");
    let portrait = covers::png(&covers::portrait(&covers::inspect(&picture(600, 900)).expect("inspect").0, covers::Shape::Portrait)).expect("png");
    fs::write(&mine, &portrait).expect("mine");
    let mut fake = FakeVibepollo::with(vec![json!({"name": "Mine", "uuid": "M", "image-path": mine.to_string_lossy()})], Vec::new());
    let game = Game::existing("Mine".into(), PathBuf::from(r"D:\Games\Mine\mine.exe"), None, 77);
    let steam = world.steam_now();
    vibepollo::repair_game_cover(&mut fake, &world.games, &steam, &world.backend.catalog(), std::slice::from_ref(&game), &game, &world.state).expect("repair");
    assert!(fake.writes().is_empty(), "a healthy cover was rewritten");

    let grid = world.data.join("grid");
    let document = vibepollo::apps(&mut fake).expect("apps");
    let cover = vibepollo::game_cover_path(&document, &game, &world.games).expect("cover path");
    let written = vibepollo::refresh_grid_capsule(&grid, &game, &cover).expect("refresh").expect("capsule written");
    assert_eq!(written, grid.join("77p.png"));
    assert_eq!(vibepollo::refresh_grid_capsule(&grid, &game, &cover).expect("again"), None, "a healthy capsule was replaced");
    let steam_game = Game { app_id: Some(400), ..game.clone() };
    assert_eq!(vibepollo::refresh_grid_capsule(&grid, &steam_game, &cover).expect("steam"), None, "Steam's own artwork was touched");
}

// ---------------------------------------------------------------------------------------------
// Chaos: every flow under each failure, with fakes only. Each test checks three things:
// the flow finishes (no panic, no hang), the user gets one plain sentence, and real files are
// untouched or a retry finishes the job.
// ---------------------------------------------------------------------------------------------

fn plain(error: &str) -> String {
    let problem = fit::steps::friendly(error);
    assert_ne!(problem.title, "The step failed", "no plain words for: {error}");
    problem.title
}

#[test]
fn chaos_no_network_scan_finishes_without_covers_and_writes_nothing() {
    let world = World::new(FakeProcesses::default());
    world.web.go_offline();
    let before = fs::read(world.shortcuts()).expect("vdf");
    let games = world.scan();
    assert!(games.iter().any(|game| game.name == "Alpha Game"));
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), before);
    assert_eq!(world.vibepollo.writes(), [] as [std::string::String; 0]);
    let check = fit::troubleshoot::check(&world.backend, Some(&world.data), "network");
    assert_eq!((check.state, check.fix), (fit::troubleshoot::State::Fail, Some("retry")));
    assert!(check.detail.contains("No internet connection"), "{}", check.detail);
}

#[test]
fn chaos_rate_limited_store_is_a_warning_and_the_scan_still_finishes() {
    let world = World::new(FakeProcesses::default());
    world.web.answer_all(429);
    let games = world.scan();
    assert!(games.iter().any(|game| game.name == "Alpha Game"));
    let check = fit::troubleshoot::check(&world.backend, Some(&world.data), "network");
    assert_eq!(check.state, fit::troubleshoot::State::Warn);
    assert!(check.detail.contains("slow down"));
}

#[test]
fn chaos_vibepollo_down_scan_finishes_and_adding_explains_it() {
    let world = World::new(FakeProcesses::default());
    world.vibepollo.fail_with("Could not reach Vibepollo at https://localhost:47990: error sending request: connection refused (os error 10061)");
    let games = world.scan();
    assert!(games.iter().any(|game| game.name == "Alpha Game"));
    let check = fit::troubleshoot::check(&world.backend, Some(&world.data), "vibepollo");
    assert_eq!((check.state, check.fix), (fit::troubleshoot::State::Fail, Some("retry")));
    assert!(check.detail.contains("not answering"), "{}", check.detail);
}

#[test]
fn chaos_vibepollo_garbage_or_signed_out_never_panics() {
    let world = World::new(FakeProcesses::default());
    world.vibepollo.answer_garbage();
    let games = world.scan();
    assert!(!games.is_empty());
    let check = fit::troubleshoot::check(&world.backend, Some(&world.data), "vibepollo");
    assert_eq!(check.fix, Some("retry"));
    assert!(check.detail.contains("does not understand"), "{}", check.detail);
    let backend = Backend { vibepollo: Arc::new(FakeVibepollo { signed_out: true, ..FakeVibepollo::default() }), ..world.backend.clone() };
    let check = fit::troubleshoot::check(&backend, Some(&world.data), "vibepollo");
    assert_eq!(check.fix, Some("vibepollo-sign-in"));
}

#[test]
fn chaos_steam_missing_gives_one_clear_answer() {
    let world = World::new(FakeProcesses::default());
    let backend = Backend { steam: Arc::new(fit::fakes::MissingSteam), ..world.backend.clone() };
    let error = fit::run_job(&backend, world.games.clone(), "scan", false, None, world.history(), &world.state).expect_err("no Steam");
    assert!(error.contains("Steam"), "{error}");
    assert!(!world.state.lock().expect("state").view.busy, "the spinner stayed on");
    let check = fit::troubleshoot::check(&backend, Some(&world.data), "steam");
    assert_eq!((check.state, check.fix), (fit::troubleshoot::State::Fail, Some("redetect-steam")));
}

#[test]
fn chaos_corrupt_shortcuts_file_is_never_overwritten() {
    let world = World::new(FakeProcesses::default());
    let garbage = b"\x00shortcuts\x00\x00\x01broken".to_vec();
    fs::write(world.shortcuts(), &garbage).expect("garbage");
    let _ = fit::run_job(&world.backend, world.games.clone(), "scan", false, None, world.history(), &world.state);
    let game = Game::new("Alpha Game".into(), world.games.join("Alpha Game").join("Alpha.exe"), world.games.join("Alpha Game"), 111, Vec::new());
    assert!(world.steam_now().commit(&[(game, Vec::new())]).is_err());
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), garbage, "a damaged shortcuts.vdf was rewritten");
    let check = fit::troubleshoot::check(&world.backend, Some(&world.data), "steam");
    assert_eq!(check.state, fit::troubleshoot::State::Fail);
    assert!(!world.state.lock().expect("state").view.busy);
}

#[test]
fn chaos_read_only_shortcuts_file_is_explained_and_left_alone() {
    let world = World::new(FakeProcesses::default());
    let before = fs::read(world.shortcuts()).expect("vdf");
    let mut permissions = fs::metadata(world.shortcuts()).expect("meta").permissions();
    permissions.set_readonly(true);
    fs::set_permissions(world.shortcuts(), permissions.clone()).expect("read-only");
    let game = Game::new("Alpha Game".into(), world.games.join("Alpha Game").join("Alpha.exe"), world.games.join("Alpha Game"), 111, Vec::new());
    let error = world.steam_now().commit(&[(game, Vec::new())]).expect_err("read-only");
    assert_eq!(plain(&error), "Fit could not write a file");
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), before);
    assert_eq!(fit::troubleshoot::check(&world.backend, Some(&world.data), "steam").state, fit::troubleshoot::State::Warn);
    #[allow(clippy::permissions_set_readonly_false)]
    permissions.set_readonly(false);
    fs::set_permissions(world.shortcuts(), permissions).expect("writable");
}

#[test]
fn chaos_damaged_collections_are_kept_before_starting_over() {
    let world = World::new(FakeProcesses::default());
    let file = world.data.join("collections.json");
    fs::write(&file, b"{\"collections\": [ {\"name\": \"FPS\"").expect("broken");
    let store: collections::Store = collections::load(&file);
    assert_eq!(store.collections, [] as [fit::collections::Collection; 0]);
    assert_eq!(fs::read(world.data.join("collections.json.broken")).expect("kept"), b"{\"collections\": [ {\"name\": \"FPS\"");
    let check = fit::troubleshoot::check(&world.backend, Some(&world.data), "collections");
    assert_eq!(check.state, fit::troubleshoot::State::Fail);
    collections::save(&file, &store).expect("save");
    assert_eq!(fit::troubleshoot::check(&world.backend, Some(&world.data), "collections").state, fit::troubleshoot::State::Warn);
}

#[test]
fn chaos_damaged_settings_are_kept_repaired_and_restorable() {
    let dir = tempfile::tempdir().expect("dir");
    let world = World::new(FakeProcesses::default());
    fs::write(dir.path().join("settings.json"), b"{ not json").expect("broken");
    let loaded = fit::settings::load(dir.path());
    assert_eq!(loaded.deck_auth, "agent");
    assert!(dir.path().join("settings.json.broken").is_file());
    let check = fit::troubleshoot::check(&world.backend, Some(dir.path()), "settings");
    assert_eq!((check.state, check.fix), (fit::troubleshoot::State::Fail, Some("repair-settings")));
    fit::troubleshoot::repair_settings(dir.path()).expect("repair");
    let check = fit::troubleshoot::check(&world.backend, Some(dir.path()), "settings");
    assert_eq!((check.state, check.fix), (fit::troubleshoot::State::Warn, Some("restore-settings")));
    fit::troubleshoot::restore_settings(dir.path()).expect("restore");
    assert_eq!(fs::read(dir.path().join("settings.json")).expect("back"), b"{ not json");
    fit::settings::load(&world.data);
}

#[test]
fn chaos_deck_disk_full_mid_sync_keeps_the_deck_consistent_and_a_retry_finishes() {
    use fit::steps::{Status, StepId};
    let world = World::new(FakeProcesses::default());
    let before = world.deck.file(".local/share/Steam/userdata/5555/config/shortcuts.vdf");
    world.deck.fail_writes_after(1, "bash: line 1: cat: write error: No space left on device");
    let run = deck_run(&world, &Recorder::new(None));
    assert_eq!(run.outcome, "failed");
    let failed = run.steps.iter().find(|step| step.status == Status::Failed).expect("failed step");
    assert_eq!(failed.problem.as_ref().expect("problem").title, "The Deck is full");
    assert_eq!(world.deck.file(".local/share/Steam/userdata/5555/config/shortcuts.vdf"), before, "shortcuts changed after a failed upload");
    world.deck.heal();
    let again = deck_run(&world, &Recorder::new(None));
    assert_eq!(again.outcome, "done", "{:?}", again.steps.iter().map(|step| (step.id, step.status)).collect::<Vec<_>>());
    assert!(again.steps.iter().all(|step| step.id != StepId::Verify || step.status == Status::Done));
}

#[test]
fn chaos_deck_disconnect_half_way_then_retry_ends_with_nothing_left_to_do() {
    let world = World::new(FakeProcesses::default());
    world.deck.fail_writes_after(3, "client_loop: send disconnect: Connection reset by peer");
    let run = deck_run(&world, &Recorder::new(None));
    assert_eq!(run.outcome, "failed");
    let failed = run.steps.iter().find(|step| step.problem.is_some()).expect("problem");
    assert_eq!(failed.problem.as_ref().expect("problem").title, "Deck asleep or offline");
    world.deck.heal();
    assert_eq!(deck_run(&world, &Recorder::new(None)).outcome, "done");
    let games = world.scan();
    let plan = fit::deck_plan(&world.backend, &games, &world.games, Some(world.data.as_path()), false, |_, _, _| {}).expect("plan");
    let files: Box<dyn deck::Files + Send> = Box::new(world.deck.clone());
    let preview = deck::preview(files.as_ref(), &plan.wanted, &plan.config).expect("preview");
    assert_eq!((preview.added, preview.updated), (0, 0), "a retried sync left work behind");
}

#[test]
fn chaos_deck_sign_in_failures_point_to_the_setup_helper() {
    let world = World::new(FakeProcesses::default());
    for (error, title) in [
        ("The Deck did not accept the password. (deck@steamdeck: Permission denied (password).)", "Wrong Deck password"),
        ("Host key verification failed. WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED!", "The Deck's SSH host key changed"),
        ("ssh: Could not resolve hostname steamdeck.local: No such host is known.", "Deck not found"),
        ("ssh: connect to host steamdeck.local port 22: Connection refused", "SSH is off on the Deck"),
        ("ssh: connect to host steamdeck.local port 22: Connection timed out", "Deck asleep or offline"),
        ("Enter the Deck's address and user name first.", "Deck address missing"),
    ] {
        assert_eq!(plain(error), title, "{error}");
        world.deck.fail_with(error);
        let check = fit::troubleshoot::check(&world.backend, Some(&world.data), "deck-sign-in");
        assert_eq!(check.state, fit::troubleshoot::State::Fail, "{error}");
        assert!(check.detail.starts_with(title), "{}", check.detail);
        assert!(check.fix.is_some());
        assert_eq!(fit::troubleshoot::check(&world.backend, Some(&world.data), "deck-space").state, fit::troubleshoot::State::Skip);
    }
    world.deck.heal();
    world.deck.set_free_kb(10_000);
    assert_eq!(fit::troubleshoot::check(&world.backend, Some(&world.data), "deck-space").state, fit::troubleshoot::State::Fail);
    world.deck.set_free_kb(5_000_000);
    assert_eq!(fit::troubleshoot::check(&world.backend, Some(&world.data), "deck-space").state, fit::troubleshoot::State::Pass);
    assert_eq!(fit::troubleshoot::check(&world.backend, Some(&world.data), "deck-steam").state, fit::troubleshoot::State::Pass);
}

#[test]
fn chaos_everything_down_at_once_still_finishes_every_flow() {
    let world = World::new(FakeProcesses::with_running(&["steam.exe"]));
    world.web.go_offline();
    world.vibepollo.fail_with("connection refused (os error 10061)");
    world.deck.fail_with("ssh: connect to host steamdeck.local port 22: Connection timed out");
    fs::write(world.data.join("collections.json"), b"oops").expect("broken");
    let before = fs::read(world.shortcuts()).expect("vdf");
    let games = world.scan();
    assert!(!games.is_empty());
    let plan = bulk::plan(&games, &[find(&games, "Alpha Game").key()], true, bulk::Target::Both);
    let failed = fit::apply_plan(&world.backend, &world.games, &plan, false, false, &world.history(), &world.state);
    assert!(failed, "adding with Steam running and Vibepollo down should report a failure");
    assert_eq!(fs::read(world.shortcuts()).expect("vdf"), before);
    assert!(!world.state.lock().expect("state").view.busy);
    for item in fit::troubleshoot::items(true) {
        let check = fit::troubleshoot::check(&world.backend, Some(&world.data), item.id);
        assert!(!check.detail.is_empty() && !check.detail.contains("os error"), "{}: {}", item.id, check.detail);
    }
}

#[test]
fn a_scan_of_5000_games_stays_quick() {
    let world = World::new(FakeProcesses::default());
    for index in 0..5000 {
        let folder = world.games.join(format!("Perf Game {index:04}"));
        fs::create_dir_all(&folder).expect("folder");
        fs::write(folder.join("game.exe"), b"MZ").expect("exe");
    }
    let start = std::time::Instant::now();
    let games = world.scan();
    let took = start.elapsed();
    println!("scan of {} games took {} ms", games.len(), took.as_millis());
    assert!(games.len() >= 5000);
    let limit = if std::env::var_os("CI").is_some() { 120 } else { 40 };
    assert!(took.as_secs() < limit, "a scan of 5000 games took {took:?}");
}
