use serde_json::Value;
use std::{
    io::Read,
    process::{Command, Stdio},
    time::{Duration, Instant},
};

struct Run {
    code: i32,
    stdout: String,
    stderr: String,
}

fn test_logs() -> std::path::PathBuf {
    std::env::temp_dir().join("fit-cli-test-logs")
}

fn cli(args: &[&str], data: &std::path::Path) -> Run {
    let mut command = Command::new(env!("CARGO_BIN_EXE_fit-steam-importer"));
    #[cfg(unix)]
    let steam = tempfile::tempdir().unwrap();
    #[cfg(unix)]
    {
        std::fs::create_dir_all(steam.path().join("config")).unwrap();
        std::fs::create_dir_all(steam.path().join("userdata/1/config/grid")).unwrap();
        std::fs::write(steam.path().join("config/loginusers.vdf"), format!("\"{}\"\n\"MostRecent\" \"1\"\n", 76_561_197_960_265_728_u64 + 1)).unwrap();
        command.env("FIT_STEAM_DIR", steam.path());
    }
    let mut child =
        command.arg("--cli").args(args).env("FIT_DATA_DIR", data).env("FIT_LOG_DIR", test_logs()).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().expect("start the exe");
    let mut stdout = child.stdout.take().expect("stdout");
    let mut stderr = child.stderr.take().expect("stderr");
    let out = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stdout.read_to_string(&mut text);
        text
    });
    let err = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let deadline = Instant::now() + Duration::from_secs(180);
    let status = loop {
        if let Some(status) = child.try_wait().expect("wait") {
            break status;
        }
        if Instant::now() > deadline {
            let _ = child.kill();
            panic!("--cli {args:?} did not finish within 180 seconds");
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    Run { code: status.code().unwrap_or(-1), stdout: out.join().unwrap_or_default(), stderr: err.join().unwrap_or_default() }
}

#[test]
fn usage_errors_exit_with_code_2_and_help_exits_cleanly() {
    let data = tempfile::tempdir().expect("temp");
    let bad = cli(&["install"], data.path());
    assert_eq!(bad.code, 2, "{}", bad.stderr);
    assert!(bad.stderr.contains("Unknown command install.") && bad.stderr.contains("Usage:"));
    let help = cli(&["--help"], data.path());
    assert_eq!(help.code, 0);
    for command in ["scan", "status", "plan-sync", "doctor", "clients"] {
        assert!(help.stdout.contains(command), "{}", help.stdout);
    }
}

#[test]
fn status_prints_json_without_opening_a_window() {
    let data = tempfile::tempdir().expect("temp");
    let started = Instant::now();
    let run = cli(&["status", "--json"], data.path());
    assert!(run.code == 0 || run.code == 1, "{}", run.stderr);
    let report: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
    for key in ["gamesFolder", "steam", "vibepollo", "steamGridDb", "deck"] {
        assert!(report.get(key).is_some(), "{key} missing");
    }
    assert!(!run.stdout.contains("password"));
    assert!(started.elapsed() < Duration::from_secs(120));
    assert!(std::fs::read_dir(data.path()).expect("data").next().is_none(), "the CLI must not write to the app data folder");
}

#[test]
fn scan_lists_a_temporary_games_folder_read_only() {
    let data = tempfile::tempdir().expect("temp");
    let games = tempfile::tempdir().expect("games");
    let folder = games.path().join("Smoke Test Game");
    std::fs::create_dir_all(&folder).expect("folder");
    std::fs::write(folder.join("SmokeTestGame.exe"), b"MZ").expect("exe");
    std::fs::write(folder.join("fit-import.json"), br#"{"name": "Smoke Test Game", "storeId": 400}"#).expect("override");
    let run = cli(&["scan", "--json", "--games", &games.path().to_string_lossy()], data.path());
    if std::env::var_os("CI").is_some() && run.stdout.contains("Steam is not installed") {
        eprintln!("skipped: no Steam on this CI runner");
        return;
    }
    assert_eq!(run.code, 0, "{}\n{}", run.stdout, run.stderr);
    let report: Value = serde_json::from_str(&run.stdout).unwrap_or_else(|error| panic!("{error}: {}", run.stdout));
    let game = report["games"].as_array().expect("games").iter().find(|game| game["name"] == "Smoke Test Game").expect("the temp game");
    assert_eq!((game["kind"].as_str(), game["status"].as_str(), game["storeId"].as_u64()), (Some("non-steam"), Some("Ready to test"), Some(400)));
    let mut files: Vec<String> = std::fs::read_dir(&folder).expect("folder").map(|entry| entry.expect("entry").file_name().to_string_lossy().into_owned()).collect();
    files.sort();
    assert_eq!(files, ["SmokeTestGame.exe", "fit-import.json"]);
    assert!(std::fs::read_dir(data.path()).expect("data").next().is_none());
    let text = cli(&["scan", "--games", &games.path().to_string_lossy()], data.path());
    assert!(text.stdout.contains("Ready to test") && text.stdout.contains("Smoke Test Game"), "{}", text.stdout);
}

#[test]
fn test_runs_keep_their_log_out_of_the_real_log_folder() {
    let data = tempfile::tempdir().expect("temp");
    let _ = cli(&["status"], data.path());
    let logs: Vec<_> = std::fs::read_dir(test_logs()).expect("logs under FIT_LOG_DIR").flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).collect();
    assert!(logs.iter().any(|name| name.starts_with("fit.") && std::path::Path::new(name).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("log"))), "{logs:?}");
}
