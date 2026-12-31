use crate::Text;
use crate::{Backend, Game, Result, Running, Shared, clients, credentials, deck, settings, steps, vibepollo};
use serde_json::{Value, json};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

pub const USAGE: &str = "Usage: \"Fit Steam Importer.exe\" --cli <command> [--json] [--games <folder>] [--dry-run] [--yes]

Commands (read-only unless uninstall gets --yes):
  scan       Scan the games folder and the Steam library, as the app does on start.
  status     Steam, Vibepollo, SteamGridDB and Steam Deck connection summary.
  plan-sync  What Sync now would add, update and remove on the Steam Deck.
  sync       With --dry-run: every Sync now step, writing nothing to the Deck.
  doctor     Check every dependency and report what is missing.
  clients    Devices paired with Vibepollo and their permissions.
  uninstall <game>  With --dry-run: what Uninstall would remove. With --yes: uninstall it (never leftovers).

Options:
  --json            Print JSON instead of text.
  --games <folder>  Use another games folder for scan, plan-sync and sync.
  --dry-run         For sync and uninstall: plan only, change nothing.
  --yes             For uninstall: really remove the game. Without it nothing is removed.";

#[derive(Debug)]
struct Options {
    command: String,
    json: bool,
    games: Option<PathBuf>,
    dry_run: bool,
    yes: bool,
    target: Option<String>,
}

fn parse(args: &[String]) -> std::result::Result<Options, String> {
    let mut command = None;
    let mut json = false;
    let mut games = None;
    let mut dry_run = false;
    let mut yes = false;
    let mut target = None;
    let mut rest = args.iter();
    while let Some(arg) = rest.next() {
        match arg.as_str() {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--yes" => yes = true,
            "--games" => games = Some(PathBuf::from(rest.next().ok_or("--games needs a folder.")?)),
            "-h" | "--help" | "help" => return Err(String::new()),
            name if command.is_none() && !name.starts_with('-') => command = Some(name.to_owned()),
            name if command.as_deref() == Some("uninstall") && target.is_none() && !name.starts_with('-') => target = Some(name.to_owned()),
            other => return Err(format!("Unknown argument {other}.")),
        }
    }
    let command = command.ok_or("Choose a command.")?;
    if !["scan", "status", "plan-sync", "sync", "doctor", "clients", "uninstall"].contains(&command.as_str()) {
        return Err(format!("Unknown command {command}."));
    }
    if command == "sync" && !dry_run {
        return Err("sync only runs with --dry-run here. Use Sync now in the app to change the Deck.".into());
    }
    if dry_run && command != "sync" && command != "uninstall" {
        return Err("--dry-run only applies to sync and uninstall.".into());
    }
    if command == "uninstall" {
        if target.is_none() {
            return Err("uninstall needs a game name.".into());
        }
        if dry_run == yes {
            return Err("uninstall needs either --dry-run to preview or --yes to remove the game.".into());
        }
    } else if yes {
        return Err("--yes only applies to uninstall.".into());
    }
    Ok(Options { command, json, games, dry_run, yes, target })
}

fn out(text: &str) {
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(text.as_bytes());
    let _ = stdout.write_all(b"\n");
    let _ = stdout.flush();
}

fn err(text: &str) {
    let mut stderr = std::io::stderr().lock();
    let _ = stderr.write_all(text.as_bytes());
    let _ = stderr.write_all(b"\n");
}

#[cfg(windows)]
fn attach_console() -> bool {
    use windows_sys::Win32::{
        Foundation::INVALID_HANDLE_VALUE,
        System::Console::{ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_OUTPUT_HANDLE},
    };
    unsafe {
        let handle = GetStdHandle(STD_OUTPUT_HANDLE);
        if !handle.is_null() && handle != INVALID_HANDLE_VALUE {
            return false;
        }
        AttachConsole(ATTACH_PARENT_PROCESS) != 0
    }
}

#[cfg(not(windows))]
fn attach_console() -> bool {
    false
}

pub fn data_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("FIT_DATA_DIR") {
        return Some(PathBuf::from(dir));
    }
    dirs::data_local_dir().map(|dir| dir.join("local.fit.steamimporter"))
}

pub fn main(args: &[String]) -> i32 {
    crate::crashlog::install();
    crate::logging::install();
    let attached = attach_console();
    if attached {
        out("");
    }
    let options = match parse(args) {
        Ok(options) => options,
        Err(message) => {
            if message.is_empty() {
                out(USAGE);
                return 0;
            }
            err(&format!("{message}\n\n{USAGE}"));
            return 2;
        }
    };
    let data = data_dir();
    if let Some(dir) = &data {
        settings::load(dir);
    }
    let result = Backend::real().map_err(anyhow::Error::from).and_then(|mut backend| {
        backend.read_only = true;
        let root = options.games.clone().unwrap_or_else(|| PathBuf::from(settings::current().games_folder));
        match options.command.as_str() {
            "scan" => scan(&backend, &root, data.as_deref()),
            "status" => Ok(status(&backend, &root, data.as_deref())),
            "plan-sync" | "sync" => plan_sync(&backend, &root, data.as_deref(), options.json, options.dry_run),
            "doctor" => Ok(doctor(&backend, &root, data.as_deref())),
            "uninstall" => uninstall_game(&backend, &root, data.as_deref(), options.target.as_deref().unwrap_or_default(), options.json, options.yes),
            _ => client_list(&backend),
        }
    });
    match result {
        Ok(report) => {
            out(&if options.json { serde_json::to_string_pretty(&report.data).unwrap_or_default() } else { report.text });
            i32::from(!report.ok)
        }
        Err(error) => {
            if options.json {
                out(&json!({"error": error.to_string()}).to_string());
            } else {
                err(&format!("Error: {error}"));
            }
            1
        }
    }
}

pub struct Report {
    pub data: Value,
    pub text: String,
    pub ok: bool,
}

fn quiet_state() -> Shared {
    Arc::new(Mutex::new(Running::default()))
}

fn scanned_state(backend: &Backend, root: &Path, data: Option<&Path>) -> Result<(Shared, PathBuf)> {
    if !root.is_dir() {
        return Err(format!("The games folder {} does not exist.", root.display()).into());
    }
    let state = quiet_state();
    let history = data.map_or_else(|| PathBuf::from("launch-tests.json"), |dir| dir.join("launch-tests.json"));
    crate::run_job(backend, root.to_owned(), "scan", false, None, history.clone(), &state)?;
    Ok((state, history))
}

fn scanned(backend: &Backend, root: &Path, data: Option<&Path>) -> Result<(Vec<Game>, Vec<crate::activity::Activity>)> {
    let (state, _) = scanned_state(backend, root, data)?;
    let running = state.lock().text()?;
    let mut games = running.view.games.clone();
    games.sort_by_key(|game| (game.app_id.is_some(), game.name.to_lowercase()));
    Ok((games, running.view.log.clone()))
}

fn uninstall_game(backend: &Backend, root: &Path, data: Option<&Path>, name: &str, json: bool, yes: bool) -> anyhow::Result<Report> {
    let (state, _) = scanned_state(backend, root, data)?;
    let games = state.lock().text()?.view.games.clone();
    let wanted = crate::uninstall::normalize(name);
    let game = games.iter().find(|game| crate::uninstall::normalize(&game.name) == wanted || game.key() == name).cloned().ok_or_else(|| anyhow::anyhow!("No game named {name} was found."))?;
    let deck_keys: std::collections::BTreeSet<String> = data.and_then(|dir| std::fs::read(dir.join("deck.json")).ok()).and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default();
    let places = crate::uninstall::Places::real();
    let plan = crate::uninstall_plan(backend, &game, root, data, &deck_keys, &places)?;
    let mut text = format!("Uninstall {} would remove {}:\n", plan.game, steps::bytes(plan.total));
    for item in &plan.items {
        text.push_str(&format!(
            "  {:<34} {:>9}  {}\n",
            item.label,
            if item.bytes > 0 { steps::bytes(item.bytes) } else { String::new() },
            item.path.as_ref().map_or_else(|| item.note.clone(), |path| path.display().to_string())
        ));
    }
    if !plan.leftovers.is_empty() {
        text.push_str("Optional leftovers (only in the app, unticked by default):\n");
    }
    for item in &plan.leftovers {
        text.push_str(&format!(
            "  {:<34} {:>9}  {}{}\n",
            item.label,
            steps::bytes(item.bytes),
            item.path.as_ref().map_or_default(|path| path.display().to_string()),
            if item.save { "  [Saves]" } else { "" }
        ));
    }
    let mut data_json = json!({"plan": plan});
    if !yes {
        text.push_str("Nothing was changed. Add --yes to uninstall.");
        return Ok(Report { data: data_json, text, ok: true });
    }
    let settings = settings::current();
    let printer = Printer { json };
    let mut tracker = steps::Tracker::new("uninstall", &game.name, &steps::StepId::UNINSTALL, &printer, None);
    let grid = crate::uninstall_context(backend, &game, data, &deck_keys).0;
    let context = crate::uninstall::Context { root, grid: grid.as_deref(), collections: Vec::new(), on_deck: deck_keys.contains(&game.key()), places: &places };
    let remove_steam = |game: &Game| crate::actions::remove_shortcuts(std::slice::from_ref(game), settings.restart_idle_steam, &state);
    let remove_vibepollo = |game: &Game| {
        let steam = backend.steam.locate()?;
        let grid = crate::steam_grid(&steam)?;
        let mut api = backend.vibepollo.connect()?;
        vibepollo::change(api.as_mut(), std::slice::from_ref(game), false, vibepollo::Library { root, steam: &steam, catalog: &backend.catalog(), state: &state }, &grid).map(|_| ())
    };
    let forget = |game: &Game| crate::forget_game(game, data);
    let deck = |_: &Game| Ok("The next Deck sync removes it".to_owned());
    let actions = crate::uninstall::Actions {
        processes: &crate::system::HostProcesses,
        trash: &crate::uninstall::SystemTrash,
        remove_steam: &remove_steam,
        remove_vibepollo: &remove_vibepollo,
        forget: &forget,
        deck: &deck,
    };
    let result = crate::uninstall::execute(&game, &plan, &context, &actions, &crate::uninstall::Choice { leftovers: Vec::new(), permanent: settings.uninstall_permanent }, &mut tracker);
    let run = tracker.finish(&result);
    data_json["steps"] = json!(run.steps);
    match result {
        Ok(freed) => {
            data_json["freed"] = json!(freed);
            Ok(Report { data: data_json, text: format!("Uninstalled {} · {} freed.", game.name, steps::bytes(freed)), ok: true })
        }
        Err(error) => {
            let problem = steps::friendly(&error);
            data_json["error"] = json!(error.to_string());
            Ok(Report { data: data_json, text: format!("{}. {}", problem.title, problem.hint), ok: false })
        }
    }
}

fn game_json(game: &Game) -> Value {
    json!({
        "name": game.name,
        "kind": if game.app_id.is_some() { "steam" } else { "non-steam" },
        "status": game.status,
        "note": game.note,
        "steamAppId": game.app_id,
        "shortcutId": game.shortcut_id,
        "storeId": game.store_id,
        "vibepollo": game.vibepollo,
        "coverIssue": game.cover_issue,
        "target": if game.target.as_os_str().is_empty() { Value::Null } else { json!(game.target) },
        "folder": game.folder,
    })
}

fn scan(backend: &Backend, root: &Path, data: Option<&Path>) -> anyhow::Result<Report> {
    let (games, events) = scanned(backend, root, data)?;
    let count = |test: &dyn Fn(&Game) -> bool| games.iter().filter(|game| test(game)).count();
    let counts = json!({
        "total": games.len(),
        "steam": count(&|game| game.app_id.is_some()),
        "nonSteam": count(&|game| game.app_id.is_none()),
        "inSteam": count(&|game| game.status == "In Steam"),
        "readyToTest": count(&|game| game.status == "Ready to test"),
        "readyToAdd": count(&|game| game.status == "Ready to add"),
        "needsReview": count(&|game| game.status == "Needs review"),
        "inVibepollo": count(&|game| game.vibepollo.is_some()),
    });
    let problems: Vec<Value> = events.iter().filter(|entry| matches!(entry.kind.as_str(), "error" | "warning")).map(|entry| json!({"message": entry.message, "detail": entry.detail})).collect();
    let mut text = format!("Games folder: {}\n", root.display());
    for game in &games {
        let place = match game.vibepollo {
            Some(vibepollo::SYNCED) => " · Synced by Vibepollo",
            Some(_) => " · In Vibepollo",
            None => "",
        };
        text.push_str(&format!("  {:<14} {}{}{}\n", game.status, game.name, place, if game.note.is_empty() || game.app_id.is_some() { String::new() } else { format!(" ({})", game.note) }));
    }
    text.push_str(&format!(
        "{} games: {} Steam, {} non-Steam ({} in Steam, {} ready to test, {} need review), {} in Vibepollo.",
        counts["total"], counts["steam"], counts["nonSteam"], counts["inSteam"], counts["readyToTest"], counts["needsReview"], counts["inVibepollo"]
    ));
    for problem in &problems {
        text.push_str(&format!("\n  ! {}: {}", problem["message"].as_str().unwrap_or_default(), problem["detail"].as_str().unwrap_or_default()));
    }
    Ok(Report { data: json!({"gamesFolder": root, "counts": counts, "games": games.iter().map(game_json).collect::<Vec<_>>(), "problems": problems}), text, ok: true })
}

fn status(backend: &Backend, root: &Path, data: Option<&Path>) -> Report {
    let settings = settings::current();
    let steam = match backend.steam.locate() {
        Ok(steam) => json!({
            "found": true,
            "path": steam.root,
            "account": steam.shortcuts.parent().and_then(Path::parent).and_then(Path::file_name).map(|name| name.to_string_lossy().into_owned()),
            "shortcutFile": steam.shortcuts,
            "shortcuts": steam.installed().map(|rows| rows.len()).ok(),
            "libraryGames": steam.library_apps().len(),
            "running": steam.running().ok(),
        }),
        Err(error) => json!({"found": false, "error": error.to_string()}),
    };
    let user = backend.vault.load(credentials::TARGET).map(|(user, _)| user);
    let vibepollo = match backend.vibepollo.connect().and_then(|mut api| vibepollo::apps(api.as_mut())) {
        Ok(apps) => json!({"url": vibepollo::Api::BASE, "user": user, "connected": true, "apps": apps["apps"].as_array().map_or(0, Vec::len)}),
        Err(error) => json!({"url": vibepollo::Api::BASE, "user": user, "connected": false, "error": error.to_string()}),
    };
    let sgdb = backend.vault.load(credentials::SGDB).is_some();
    let games = json!({"path": root, "exists": root.is_dir(), "folders": crate::catalog::game_folders(root).len()});
    let deck = json!({"enabled": settings.deck_enabled, "target": format!("{}@{}", settings.deck_user, settings.deck_host)});
    let mut text = String::new();
    text.push_str(&format!("Games folder  {} ({} game folders)\n", root.display(), games["folders"]));
    text.push_str(&match steam["found"].as_bool() {
        Some(true) => format!(
            "Steam         {} · account {} · {} shortcuts · {} library games · {}\n",
            steam["path"].as_str().unwrap_or_default(),
            steam["account"].as_str().unwrap_or("?"),
            steam["shortcuts"],
            steam["libraryGames"],
            if steam["running"] == true { "running" } else { "not running" }
        ),
        _ => format!("Steam         not found: {}\n", steam["error"].as_str().unwrap_or_default()),
    });
    text.push_str(&match vibepollo["connected"].as_bool() {
        Some(true) => format!("Vibepollo     {} · signed in as {} · {} apps\n", vibepollo::Api::BASE, user.as_deref().unwrap_or("?"), vibepollo["apps"]),
        _ => format!("Vibepollo     {} · {}\n", vibepollo::Api::BASE, vibepollo["error"].as_str().unwrap_or_default()),
    });
    text.push_str(&format!("SteamGridDB   {}\n", if sgdb { "key saved" } else { "no key" }));
    text.push_str(&format!("Steam Deck    {} · {}\n", if settings.deck_enabled { "enabled" } else { "off" }, deck["target"].as_str().unwrap_or_default()));
    text.push_str(&format!("App data      {}", data.map_or_else(|| "unknown".into(), |dir| dir.display().to_string())));
    Report { ok: steam["found"] == true, data: json!({"gamesFolder": games, "steam": steam, "vibepollo": vibepollo, "steamGridDb": {"keySaved": sgdb}, "deck": deck, "dataDir": data}), text }
}

struct Printer {
    json: bool,
}

impl steps::Sink for Printer {
    fn emit(&self, event: &steps::Event) {
        if self.json {
            return;
        }
        match event {
            steps::Event::Start { run } => out(&format!("Steam Deck {} · {}", run.target, run.kind)),
            steps::Event::Step { step, .. } if !matches!(step.status, steps::Status::Running | steps::Status::Pending) => out(&steps::text_line(step)),
            _ => {}
        }
    }
}

fn plan_sync(backend: &Backend, root: &Path, data: Option<&Path>, json: bool, dry_run: bool) -> anyhow::Result<Report> {
    let settings = settings::current();
    let (games, _) = scanned(backend, root, data)?;
    let plan = crate::deck_plan(backend, &games, root, data, false, |_, _, _| {})?;
    let printer = Printer { json };
    let target = format!("{}@{}", settings.deck_user, settings.deck_host);
    let mut tracker = steps::Tracker::new(if dry_run { "sync --dry-run" } else { "plan-sync" }, &target, if dry_run { &steps::StepId::SYNC } else { &steps::StepId::PLAN }, &printer, None);
    let result = deck::connect(&mut tracker, backend.deck.as_ref(), &settings.deck_user, &settings.deck_host).and_then(|files| crate::deck_apply(files.as_ref(), &plan, 0, true, &mut tracker));
    let run = tracker.finish(&result);
    let report = match result {
        Ok(report) => report,
        Err(error) => {
            let problem = steps::friendly(&error);
            return Ok(Report { text: format!("{}. {}", problem.title, problem.hint), data: json!({"deck": target, "error": error.to_string(), "problem": problem, "steps": run.steps}), ok: false });
        }
    };
    let wanted: Vec<Value> = plan
        .wanted
        .iter()
        .map(|item| json!({"title": item.title, "launch": if item.steam { "steam" } else { "executable" }, "artwork": item.art.len(), "shortcutId": deck::appid(&item.title)}))
        .collect();
    let collections: Vec<Value> = plan.config.extra.iter().map(|(id, name, titles)| json!({"id": id, "name": name, "games": titles.len()})).collect();
    let mut text = format!("Steam Deck {target} · Steam account {} · Moonlight host {}\n", report.user, report.host);
    for item in &plan.wanted {
        text.push_str(&format!("  {} {}\n", if item.steam { "Steam    " } else { "Non-Steam" }, item.title));
    }
    for (_, name, titles) in &plan.config.extra {
        text.push_str(&format!("  Collection {name}: {} game(s)\n", titles.len()));
    }
    text.push_str(&format!("Sync now would add {}, update {} and remove {} shortcut(s), with {} artwork file(s). Nothing was changed.", report.added, report.updated, report.removed, report.artwork));
    Ok(Report {
        data: json!({"deck": target, "dryRun": dry_run, "user": report.user, "moonlightHost": report.host, "added": report.added, "updated": report.updated, "removed": report.removed, "artwork": report.artwork, "shortcuts": wanted, "collections": collections, "steps": run.steps}),
        text,
        ok: true,
    })
}

struct Check {
    name: &'static str,
    ok: bool,
    detail: String,
}

#[cfg(windows)]
fn webview2() -> Option<String> {
    use winreg::{
        RegKey,
        enums::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE},
    };
    let key = r"Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}";
    [(HKEY_LOCAL_MACHINE, format!(r"SOFTWARE\WOW6432Node\{key}")), (HKEY_LOCAL_MACHINE, format!(r"SOFTWARE\{key}")), (HKEY_CURRENT_USER, format!(r"Software\{key}"))]
        .into_iter()
        .find_map(|(hive, path)| RegKey::predef(hive).open_subkey(path).ok()?.get_value::<String, _>("pv").ok().filter(|version| !version.is_empty() && version != "0.0.0.0"))
}

pub fn doctor(backend: &Backend, root: &Path, data: Option<&Path>) -> Report {
    let settings = settings::current();
    let mut checks = Vec::new();
    let mut check = |name, result: Result<String>| {
        checks.push(match result {
            Ok(detail) => Check { name, ok: true, detail },
            Err(detail) => Check { name, ok: false, detail: detail.to_string() },
        });
    };
    check("App data folder", data.filter(|dir| dir.is_dir()).map(|dir| dir.display().to_string()).ok_or_else(|| "Not created yet. Open Fit once.".into()));
    #[cfg(windows)]
    check("WebView2 runtime", webview2().map(|version| format!("Version {version}")).ok_or_else(|| "Microsoft Edge WebView2 Runtime is not installed.".into()));
    check(
        "Games folder",
        if root.is_dir() { Ok(format!("{} ({} game folders)", root.display(), crate::catalog::game_folders(root).len())) } else { Err(format!("{} does not exist.", root.display()).into()) },
    );
    let located = backend.steam.locate();
    check("Steam", located.as_ref().map(|steam| format!("{} · {}", steam.root.display(), if steam.running().unwrap_or(false) { "running" } else { "not running" })).map_err(Clone::clone));
    check("Steam shortcuts", located.as_ref().map_err(Clone::clone).and_then(|steam| steam.installed().map(|rows| format!("{} shortcut(s) in {}", rows.len(), steam.shortcuts.display()))));
    check(
        "Steam grid folder",
        located.as_ref().map_err(Clone::clone).and_then(crate::steam_grid).map(|grid| format!("{}{}", grid.display(), if grid.is_dir() { "" } else { " (created on first import)" })),
    );
    let signed_in = backend.vibepollo.signed_in();
    check("Vibepollo sign-in", if signed_in { Ok("Saved in the system credential store".into()) } else { Err("Not signed in. Sign in under Settings → Integrations → Vibepollo.".into()) });
    check(
        "Vibepollo web API",
        backend.vibepollo.connect().and_then(|mut api| vibepollo::apps(api.as_mut())).map(|apps| format!("{} · {} apps", vibepollo::Api::BASE, apps["apps"].as_array().map_or(0, Vec::len))),
    );
    check("SteamGridDB key", Ok(if backend.vault.load(credentials::SGDB).is_some() { "Saved".into() } else { "Not set (optional)".into() }));
    if settings.deck_enabled {
        check(
            "OpenSSH client",
            crate::steam::hidden(crate::platform::SSH)
                .arg("-V")
                .output()
                .text()
                .and_then(|out| if out.status.success() { Ok(String::from_utf8_lossy(&out.stderr).trim().to_owned()) } else { Err("Install the OpenSSH client.".into()) }),
        );
        check("Steam Deck", crate::deck_files(backend).and_then(|files| deck::user_id(files.as_ref())).map(|user| format!("{}@{} · Steam account {user}", settings.deck_user, settings.deck_host)));
    }
    let ok = checks.iter().all(|check| check.ok);
    let text = checks.iter().map(|check| format!("{} {:<20} {}", if check.ok { "[ok]  " } else { "[FAIL]" }, check.name, check.detail)).collect::<Vec<_>>().join("\n")
        + if ok { "\nEverything Fit needs is in place." } else { "\nSome checks failed." };
    Report { data: json!({"ok": ok, "checks": checks.iter().map(|check| json!({"name": check.name, "ok": check.ok, "detail": check.detail})).collect::<Vec<_>>()}), text, ok }
}

pub fn permission_names(perm: u64) -> Vec<&'static str> {
    [
        (clients::LIST, "list apps"),
        (clients::VIEW, "view apps"),
        (clients::LAUNCH, "launch apps"),
        (clients::CLIPBOARD_SET, "set clipboard"),
        (clients::CLIPBOARD_READ, "read clipboard"),
        (clients::SERVER_COMMAND, "server commands"),
        (clients::FILE_UPLOAD, "upload files"),
        (clients::FILE_DOWNLOAD, "download files"),
        (clients::INPUT_CONTROLLER, "controller"),
        (clients::INPUT_TOUCH, "touch"),
        (clients::INPUT_PEN, "pen"),
        (clients::INPUT_MOUSE, "mouse"),
        (clients::INPUT_KEYBOARD, "keyboard"),
    ]
    .into_iter()
    .filter(|(bit, _)| perm & bit != 0)
    .map(|(_, name)| name)
    .collect()
}

pub fn preset_name(perm: u64) -> Option<&'static str> {
    match perm & clients::ALL {
        clients::GAME_STREAMING => Some("Game streaming (recommended)"),
        clients::ALL => Some("Full access"),
        _ => None,
    }
}

pub fn utc(ms: u64) -> String {
    let seconds = ms / 1000;
    let days = (seconds / 86_400) as i64;
    let (hour, minute) = ((seconds % 86_400) / 3600, (seconds % 3600) / 60);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era = (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 { month_index + 3 } else { month_index - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

fn client_list(backend: &Backend) -> anyhow::Result<Report> {
    let mut api = backend.vibepollo.connect()?;
    let list = clients::list_with(api.as_mut())?;
    let mut text = format!("{} paired client(s)\n", list.len());
    let data: Vec<Value> = list.iter().map(|client| {
        let seen = client.last_seen.map(utc);
        let permissions = preset_name(client.perm).map_or_else(|| format!("Custom: {}", permission_names(client.perm).join(", ")), str::to_owned);
        text.push_str(&format!("  {:<20} {:<8} last seen {:<22} {}{}{}\n", client.name, if client.connected { "online" } else { "offline" }, seen.as_deref().unwrap_or("never"), permissions,
            if client.display_mode.is_empty() { String::new() } else { format!(" · display {}", client.display_mode) },
            if client.allow_client_commands { "" } else { " · client commands off" }));
        json!({"uuid": client.uuid, "name": client.name, "online": client.connected, "lastSeen": client.last_seen, "lastSeenUtc": seen, "perm": client.perm, "preset": preset_name(client.perm), "permissions": permission_names(client.perm), "displayMode": client.display_mode, "allowClientCommands": client.allow_client_commands})
    }).collect();
    Ok(Report { data: json!({"clients": data}), text: text.trim_end().to_owned(), ok: true })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments_are_parsed_strictly() {
        let args = |list: &[&str]| list.iter().map(|arg| (*arg).to_owned()).collect::<Vec<_>>();
        let options = parse(&args(&["scan", "--json", "--games", r"E:\Games"])).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!((options.command.as_str(), options.json, options.games), ("scan", true, Some(PathBuf::from(r"E:\Games"))));
        assert!(parse(&args(&["install"])).is_err());
        assert!(parse(&args(&["scan", "--force"])).is_err());
        assert!(parse(&args(&[])).is_err());
        assert_eq!(parse(&args(&["--help"])).err().as_deref(), Some(""));
        let uninstall = parse(&args(&["uninstall", "Hades II", "--dry-run"])).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!((uninstall.target.as_deref(), uninstall.dry_run, uninstall.yes), (Some("Hades II"), true, false));
        assert!(parse(&args(&["uninstall", "Hades"])).unwrap_err().contains("--yes"));
        assert!(parse(&args(&["uninstall", "--dry-run"])).unwrap_err().contains("game name"));
        assert!(parse(&args(&["uninstall", "Hades", "--dry-run", "--yes"])).is_err());
        assert!(parse(&args(&["scan", "--yes"])).is_err());
        assert!(parse(&args(&["uninstall", "Hades", "--yes"])).is_ok_and(|options| options.yes));
    }

    #[test]
    fn last_seen_is_shown_in_utc() {
        assert_eq!(utc(0), "1970-01-01 00:00 UTC");
        assert_eq!(utc(1_765_000_000_000), "2025-12-06 05:46 UTC");
        assert_eq!(utc(951_782_400_000), "2000-02-29 00:00 UTC");
    }

    #[test]
    fn permissions_are_named_like_the_clients_page() {
        assert_eq!(preset_name(clients::GAME_STREAMING), Some("Game streaming (recommended)"));
        assert_eq!(preset_name(clients::ALL), Some("Full access"));
        assert_eq!(preset_name(clients::LIST | clients::INPUT_MOUSE), None);
        assert_eq!(permission_names(clients::LIST | clients::INPUT_MOUSE), ["list apps", "mouse"]);
    }
}
