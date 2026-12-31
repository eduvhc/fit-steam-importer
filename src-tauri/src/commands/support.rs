//! Troubleshoot and Report a problem. Both only read, except the fixes the user clicks; nothing is uploaded.
use crate::*;
use serde::Serialize;
use std::path::PathBuf;
use tauri::State;

fn dirs(state: &State<'_, Shared>) -> Result<(Option<PathBuf>, PathBuf)> {
    let running = state.lock().text()?;
    Ok((running.data_dir.clone(), running.root.clone().unwrap_or_else(|| PathBuf::from(settings::current().games_folder))))
}

#[tauri::command]
pub(crate) fn troubleshoot_items() -> Vec<troubleshoot::Item> {
    troubleshoot::items(settings::current().deck_enabled)
}

#[tauri::command]
pub(crate) async fn troubleshoot_check(id: String, state: State<'_, Shared>) -> Result<troubleshoot::Check> {
    let (dir, _) = dirs(&state)?;
    blocking(move || Ok(troubleshoot::check(&Backend::real()?, dir.as_deref(), &id))).await
}

#[tauri::command]
pub(crate) fn troubleshoot_fix(id: String, state: State<'_, Shared>) -> Result<String> {
    let (dir, _) = dirs(&state)?;
    let dir = dir.ok_or("The app data folder is not ready.")?;
    match id.as_str() {
        "repair-settings" => troubleshoot::repair_settings(&dir),
        "restore-settings" => troubleshoot::restore_settings(&dir),
        "clear-store-cache" => troubleshoot::clear_store_cache(&dir),
        _ => Err("Unknown fix.".into()),
    }
}

#[derive(Serialize, specta::Type)]
pub(crate) struct File {
    name: String,
    text: String,
}

#[derive(Serialize, specta::Type)]
pub(crate) struct Preview {
    summary: String,
    files: Vec<File>,
}

#[cfg(not(windows))]
fn platform_name() -> String {
    format!("{} {}", std::env::consts::OS, std::env::consts::ARCH)
}
#[cfg(windows)]
fn platform_name() -> String {
    use winreg::{RegKey, enums::HKEY_LOCAL_MACHINE};
    let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion");
    let read = |name: &str| key.as_ref().ok().and_then(|key| key.get_value::<String, _>(name).ok()).unwrap_or_default();
    format!("{} {} (build {})", read("ProductName"), read("DisplayVersion"), read("CurrentBuild")).trim().to_owned()
}

fn settings_summary(current: &settings::Settings) -> String {
    let value = serde_json::to_value(current).unwrap_or_default();
    let mut lines = Vec::new();
    for (name, value) in value.as_object().into_iter().flatten() {
        let shown = match value {
            serde_json::Value::Bool(_) | serde_json::Value::Number(_) => value.to_string(),
            serde_json::Value::Array(items) => format!("{} item(s)", items.len()),
            serde_json::Value::String(text) if ["deckAuth", "theme", "coverShape", "deleteMode"].contains(&name.as_str()) => text.clone(),
            serde_json::Value::String(text) => {
                if text.is_empty() {
                    "(empty)".into()
                } else {
                    "(set)".into()
                }
            }
            _ => "(set)".into(),
        };
        lines.push(format!("{name}: {shown}"));
    }
    lines.join("\n")
}

fn build(context: &str, state: &State<'_, Shared>) -> Result<Preview> {
    let (dir, root) = dirs(state)?;
    let current = settings::current();
    let backend = Backend::real()?;
    let account = backend.steam.locate().ok().and_then(|steam| steam.shortcuts.parent()?.parent()?.file_name().map(|name| name.to_string_lossy().into_owned()));
    let private = report::private_words(&current, account, credentials::load().map(|(user, _)| user));
    let clean = |text: &str| report::redact(text, &private);
    let last = steps::last(dir.as_deref());
    let last_run = last.as_ref().map_or_else(
        || "none yet".into(),
        |run| {
            let steps: Vec<String> = run
                .steps
                .iter()
                .map(|step| match &step.problem {
                    Some(problem) => format!("  {:?} {:?}: {}", step.id, step.status, problem.title),
                    None => format!("  {:?} {:?}", step.id, step.status),
                })
                .collect();
            format!("{} · {}\n{}", run.kind, run.outcome, steps.join("\n"))
        },
    );
    let summary = clean(&format!("Fit Steam Importer {}\n{}\n\n{}\n\nLast Deck run: {}", env!("CARGO_PKG_VERSION"), platform_name(), context.trim(), last_run));
    let doctor = cli::doctor(&backend, &root, dir.as_deref()).text;
    let mut files = vec![File { name: "report.txt".into(), text: clean(&format!("{summary}\n\nChecks\n{doctor}\n\nSettings\n{}\n", settings_summary(&current))) }];
    if let Some(dir) = &dir {
        if let Some(log) = report::read_tail(&dir.join("debug.log")) {
            files.push(File { name: "debug.log".into(), text: clean(&log) });
        }
        if let Some(file) = crashlog::folder().as_deref().and_then(crate::logging::newest)
            && let Some(log) = report::read_tail(&file)
        {
            files.push(File { name: "fit.log".into(), text: clean(&log) });
        }
        for name in ["crash.log", "crash.1.log"] {
            if let Some(log) = crashlog::folder().and_then(|folder| report::read_tail(&folder.join(name))) {
                files.push(File { name: name.into(), text: clean(&log) });
            }
        }
        if let Some(run) = last {
            files.push(File { name: "last-deck-run.json".into(), text: clean(&serde_json::to_string_pretty(&run).unwrap_or_default()) });
        }
    }
    Ok(Preview { summary, files })
}

/// Exactly what would be shared, already redacted.
#[tauri::command]
pub(crate) fn report_preview(context: String, state: State<'_, Shared>) -> Result<Preview> {
    build(&context, &state)
}

/// Writes the redacted bundle to Downloads and shows it in Explorer.
#[tauri::command]
pub(crate) fn report_save(context: String, state: State<'_, Shared>) -> Result<String> {
    let preview = build(&context, &state)?;
    let folder = dirs::download_dir().filter(|folder| folder.is_dir()).or_else(|| state.lock().ok()?.data_dir.clone()).ok_or("No folder to save the report in.")?;
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or_default(|time| time.as_secs());
    let file = folder.join(format!("fit-report-{}.zip", cli::utc(stamp * 1000).replace([' ', ':'], "-").trim_end_matches("-UTC")));
    let bytes = report::zip(&preview.files.iter().map(|file| (file.name.clone(), file.text.clone().into_bytes())).collect::<Vec<_>>());
    system::write_atomic(&file, &bytes)?;
    #[cfg(not(windows))]
    let _ = crate::platform::open(&folder, false);
    #[cfg(windows)]
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{}", file.display())).spawn();
    Ok(file.file_name().map_or_default(|name| name.to_string_lossy().into_owned()))
}

/// Opens a prefilled GitHub issue in the browser. The user reads it and submits it themselves.
#[tauri::command]
pub(crate) fn report_open(title: String, description: String, summary: String) -> Result<()> {
    report::open_link(&report::issue_url(&title, &description, &summary))
}

#[tauri::command]
pub(crate) fn support_open_link(url: String) -> Result<()> {
    report::open_link(&url)
}

/// This area's commands, routed here by their name prefix (see `commands::handler`).
pub(crate) fn handler() -> impl Fn(tauri::ipc::Invoke) -> bool + Send + Sync + 'static {
    tauri::generate_handler![troubleshoot_items, troubleshoot_check, troubleshoot_fix, report_preview, report_save, report_open, support_open_link]
}
