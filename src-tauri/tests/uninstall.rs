use fit::{
    Game, Result,
    fakes::FakeProcesses,
    steps::{Event, Sink, Status, StepId, Tracker},
    uninstall::{self, Actions, Choice, Context, Places, Trash},
};
use std::{
    cell::RefCell,
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicBool, Ordering},
};

#[derive(Default)]
struct FakeTrash {
    calls: RefCell<Vec<(PathBuf, bool)>>,
    fail: Vec<String>,
}

impl Trash for FakeTrash {
    fn remove(&self, path: &Path, permanent: bool) -> Result<()> {
        if self.fail.iter().any(|name| path.ends_with(name)) {
            return Err(format!("{} is in use", path.display()).into());
        }
        self.calls.borrow_mut().push((path.to_owned(), permanent));
        if path.is_dir() { Ok(fs::remove_dir_all(path)?) } else { Ok(fs::remove_file(path)?) }
    }
}

struct Steps {
    events: RefCell<Vec<Event>>,
    cancel_after: Option<StepId>,
    cancel: AtomicBool,
}

impl Steps {
    fn new(cancel_after: Option<StepId>) -> Self {
        Self { events: RefCell::new(Vec::new()), cancel_after, cancel: AtomicBool::new(false) }
    }
}

impl Sink for Steps {
    fn emit(&self, event: &Event) {
        if let (Event::Step { step, .. }, Some(id)) = (event, self.cancel_after)
            && step.id == id
            && step.status == Status::Done
        {
            self.cancel.store(true, Ordering::SeqCst);
        }
        self.events.borrow_mut().push(event.clone());
    }
}

struct World {
    _temp: tempfile::TempDir,
    root: PathBuf,
    places: Places,
    game: Game,
}

fn write(path: &Path, bytes: usize) {
    fs::create_dir_all(path.parent().expect("parent")).expect("dir");
    fs::write(path, vec![7u8; bytes]).expect("write");
}

fn world() -> World {
    let temp = tempfile::tempdir().expect("temp");
    let base = temp.path().to_owned();
    let root = base.join("Games");
    write(&root.join("Hades").join("Hades.exe"), 1000);
    write(&root.join("Hades").join("Content").join("pack.bin"), 4000);
    write(&root.join("Hades II").join("Hades2.exe"), 10);
    let places = Places {
        roaming: Some(base.join("Roaming")),
        local: Some(base.join("Local")),
        my_games: Some(base.join("My Games")),
        saved_games: Some(base.join("Saved Games")),
        shader_caches: vec![base.join("Local").join("NVIDIA").join("DXCache")],
        start_menu: vec![base.join("Start")],
        desktop: vec![base.join("Desktop")],
    };
    write(&base.join("Roaming").join("Supergiant Games").join("Hades").join("Profile1.sav"), 300);
    write(&base.join("Roaming").join("Supergiant Games").join("Hades II").join("Profile1.sav"), 300);
    write(&base.join("Local").join("Hades").join("log.txt"), 50);
    write(&base.join("Local").join("HadesTools").join("x.txt"), 50);
    write(&base.join("Saved Games").join("Hades").join("slot1"), 20);
    write(&base.join("Local").join("NVIDIA").join("DXCache").join("hades").join("cache.bin"), 70);
    write(&base.join("Start").join("Hades.lnk"), 1);
    write(&base.join("Start").join("Hades II.lnk"), 1);
    write(&base.join("Desktop").join("Hades.url"), 1);
    write(&base.join("Desktop").join("Hades Notes.txt"), 1);
    let game = Game { folder: root.join("Hades"), target: root.join("Hades").join("Hades.exe"), ..Game::review("Hades".into(), String::new()) };
    World { _temp: temp, root, places, game }
}

fn context(world: &World) -> Context<'_> {
    Context { root: &world.root, grid: None, collections: Vec::new(), on_deck: false, places: &world.places }
}

#[test]
fn guards_refuse_paths_outside_the_root_links_and_drive_roots() {
    let world = world();
    assert!(uninstall::guard(&world.root, &world.root.join("Hades")).is_ok());
    assert!(uninstall::guard(&world.root, &world.root).unwrap_err().contains("is outside"));
    assert!(uninstall::guard(&world.root, &world.root.join("Hades").join("..").join("..").join("Roaming")).unwrap_err().contains("is outside"));
    assert!(uninstall::guard(&world.root, &world.root.join("Missing")).is_err());
    #[cfg(unix)]
    let drive = PathBuf::from("/");
    #[cfg(windows)]
    let drive = PathBuf::from(std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into()) + "\\");
    assert!(uninstall::guard(&drive, &world.root.join("Hades")).unwrap_err().contains("drive root"));
    assert!(uninstall::guard(&world.root, &drive).is_err());
    let junction = world.root.join("Linked");
    #[cfg(unix)]
    std::os::unix::fs::symlink(world.root.parent().expect("base").join("Roaming"), &junction).unwrap();
    #[cfg(windows)]
    let made = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(&junction).arg(world.root.parent().expect("base").join("Roaming")).output().expect("mklink");
    #[cfg(windows)]
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
    assert!(uninstall::guard(&world.root, &junction).unwrap_err().contains("link or junction"));
    let game = Game { folder: junction.clone(), ..world.game.clone() };
    assert!(uninstall::plan(&game, &context(&world)).is_err());
    assert!(world.root.parent().expect("base").join("Roaming").join("Supergiant Games").is_dir(), "the junction target must be untouched");
    assert!(uninstall::guard_leftover(&world.places, &world.root.join("Hades")).is_err());
    assert!(uninstall::plan(&Game { app_id: Some(10), ..world.game.clone() }, &context(&world)).unwrap_err().contains("Steam games"));
}

#[test]
fn leftovers_match_exact_names_only_and_flag_saves() {
    let world = world();
    let plan = uninstall::plan(&world.game, &context(&world)).expect("plan");
    assert_eq!(plan.items[0].bytes, 5000);
    let base = world.root.parent().expect("base");
    let mut found: Vec<(String, bool)> =
        plan.leftovers.iter().map(|item| (item.path.as_ref().expect("path").strip_prefix(base).expect("inside").display().to_string().replace('/', "\\"), item.save)).collect();
    found.sort();
    assert_eq!(
        found,
        [
            (r"Desktop\Hades.url".to_owned(), false),
            (r"Local\Hades".to_owned(), false),
            (r"Local\NVIDIA\DXCache\hades".to_owned(), false),
            (r"Roaming\Supergiant Games\Hades".to_owned(), false),
            (r"Saved Games\Hades".to_owned(), true),
            (r"Start\Hades.lnk".to_owned(), false),
        ]
    );
    assert!(plan.leftovers.iter().all(|item| item.optional));
    assert_eq!(uninstall::names(&Game { name: "Hades™".into(), ..world.game.clone() }), ["hades"]);
    assert_eq!(uninstall::names(&Game { name: "Go".into(), folder: PathBuf::from("Go"), ..world.game.clone() }), [] as [std::string::String; 0]);
}

fn uninstall_with(world: &World, plan: &uninstall::Plan, trash: &FakeTrash, processes: &FakeProcesses, choice: &Choice, steps: &Steps) -> (Result<u64>, fit::steps::Run, Vec<&'static str>) {
    let calls = RefCell::new(Vec::new());
    let remove_steam = |_: &Game| {
        calls.borrow_mut().push("steam");
        Ok(())
    };
    let remove_vibepollo = |_: &Game| {
        calls.borrow_mut().push("vibepollo");
        Ok(())
    };
    let forget = |_: &Game| {
        calls.borrow_mut().push("forget");
        Ok(vec!["Forgot the launch test".into()])
    };
    let deck = |_: &Game| {
        calls.borrow_mut().push("deck");
        Ok("Queued".into())
    };
    let actions = Actions { processes, trash, remove_steam: &remove_steam, remove_vibepollo: &remove_vibepollo, forget: &forget, deck: &deck };
    let mut tracker = Tracker::new("uninstall", "Hades", &StepId::UNINSTALL, steps, Some(&steps.cancel));
    let result = uninstall::execute(&world.game, plan, &context(world), &actions, choice, &mut tracker);
    let run = tracker.finish(&result);
    let calls = calls.into_inner();
    (result, run, calls)
}

#[test]
fn the_folder_goes_to_the_recycle_bin_unless_permanent_is_chosen() {
    for permanent in [false, true] {
        let world = world();
        let plan = uninstall::plan(&world.game, &context(&world)).expect("plan");
        let trash = FakeTrash::default();
        let steps = Steps::new(None);
        let (result, run, calls) = uninstall_with(&world, &plan, &trash, &FakeProcesses::default(), &Choice { leftovers: Vec::new(), permanent }, &steps);
        assert_eq!(result.expect("uninstall"), 5000);
        assert_eq!(run.outcome, "done");
        assert_eq!(calls, ["forget"]);
        let recorded = trash.calls.borrow();
        assert_eq!(recorded.len(), 1);
        assert!(recorded[0].0.ends_with("Hades") && recorded[0].1 == permanent);
        assert!(!world.root.join("Hades").exists() && world.root.join("Hades II").exists());
        let status = |id| run.steps.iter().find(|step| step.id == id).expect("step").status;
        assert_eq!((status(StepId::Steam), status(StepId::Vibepollo), status(StepId::Folder), status(StepId::Leftovers)), (Status::Skipped, Status::Skipped, Status::Done, Status::Skipped));
    }
}

#[test]
fn a_running_game_is_refused_before_anything_changes() {
    let world = world();
    let plan = uninstall::plan(&world.game, &context(&world)).expect("plan");
    let trash = FakeTrash::default();
    let steps = Steps::new(None);
    let (result, run, calls) = uninstall_with(&world, &plan, &trash, &FakeProcesses::with_running(&["hades.exe"]), &Choice { leftovers: Vec::new(), permanent: false }, &steps);
    assert!(result.unwrap_err().contains("Hades.exe is running"));
    assert_eq!(run.steps[0].problem.as_ref().expect("problem").title, "The game is running");
    assert!(calls.is_empty() && trash.calls.borrow().is_empty() && world.root.join("Hades").exists());
}

#[test]
fn a_failed_leftover_is_reported_and_the_rest_are_removed() {
    let world = world();
    let game = Game { shortcut_id: Some(77), vibepollo: Some(fit::vibepollo::ADDED), ..world.game.clone() };
    let world = World { game, ..world };
    let plan = uninstall::plan(&world.game, &context(&world)).expect("plan");
    let chosen: Vec<PathBuf> = plan.leftovers.iter().filter(|item| !item.save).filter_map(|item| item.path.clone()).collect();
    let trash = FakeTrash { fail: vec!["Hades.lnk".into()], ..FakeTrash::default() };
    let steps = Steps::new(None);
    let (result, run, calls) = uninstall_with(&world, &plan, &trash, &FakeProcesses::default(), &Choice { leftovers: chosen.clone(), permanent: false }, &steps);
    assert!(result.unwrap_err().contains("1 leftover(s) could not be removed"));
    assert_eq!(calls, ["steam", "vibepollo", "forget"]);
    assert_eq!(run.outcome, "failed");
    let leftovers = run.steps.iter().find(|step| step.id == StepId::Leftovers).expect("step");
    assert_eq!((leftovers.status, leftovers.problem.as_ref().expect("problem").title.as_str()), (Status::Failed, "Some leftovers were kept"));
    assert!(!world.root.join("Hades").exists());
    let base = world.root.parent().expect("base");
    assert!(base.join("Start").join("Hades.lnk").exists());
    assert!(!base.join("Local").join("Hades").exists() && !base.join("Desktop").join("Hades.url").exists());
    assert!(base.join("Saved Games").join("Hades").exists(), "saves that were not ticked stay");
    assert!(base.join("Local").join("HadesTools").exists() && base.join("Roaming").join("Supergiant Games").join("Hades II").exists());
    let stranger = Choice { leftovers: vec![base.join("Local").join("HadesTools")], permanent: false };
    let (result, _, _) = uninstall_with(&world, &plan, &FakeTrash::default(), &FakeProcesses::default(), &stranger, &Steps::new(None));
    assert!(result.is_err());
    assert!(base.join("Local").join("HadesTools").exists());
}

#[test]
fn cancel_stops_before_the_folder_is_removed() {
    let world = world();
    let plan = uninstall::plan(&world.game, &context(&world)).expect("plan");
    let trash = FakeTrash::default();
    let steps = Steps::new(Some(StepId::Forget));
    let (result, run, _) = uninstall_with(&world, &plan, &trash, &FakeProcesses::default(), &Choice { leftovers: Vec::new(), permanent: true }, &steps);
    assert_eq!(result.unwrap_err(), fit::steps::CANCELLED);
    assert_eq!(run.outcome, "cancelled");
    assert!(world.root.join("Hades").exists() && trash.calls.borrow().is_empty());
}

#[test]
fn system_trash_deletes_permanently_inside_a_temp_folder() {
    let temp = tempfile::tempdir().expect("temp");
    let folder = temp.path().join("Gone");
    write(&folder.join("a.bin"), 5);
    uninstall::SystemTrash.remove(&folder, true).expect("remove");
    assert!(!folder.exists());
}
