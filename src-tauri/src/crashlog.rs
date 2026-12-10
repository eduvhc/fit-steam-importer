use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
};

const LIMIT: u64 = 512 * 1024;
const KEEP: usize = 3;

pub fn folder() -> Option<PathBuf> {
    // FIT_LOG_DIR (tests and the CLI smoke run) keeps their logs out of the real app's log folder.
    if let Some(folder) = std::env::var_os("FIT_LOG_DIR") {
        return Some(PathBuf::from(folder));
    }
    std::env::var_os("LOCALAPPDATA").map(|base| PathBuf::from(base).join("local.fit.steamimporter").join("logs"))
}

pub fn install() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let place = info.location().map_or_default(|at| format!(" at {}:{}", at.file(), at.line()));
        let message =
            info.payload().downcast_ref::<&str>().map(std::string::ToString::to_string).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "unknown panic".into());
        let thread = std::thread::current().name().unwrap_or("unnamed").to_owned();
        record(&format!("panic in thread {thread}{place}: {message}\n{}", std::backtrace::Backtrace::force_capture()));
        previous(info);
    }));
}

pub fn record(text: &str) {
    if let Some(folder) = folder() {
        let _ = append(&folder, text);
    }
}

pub fn append(folder: &Path, text: &str) -> std::io::Result<()> {
    fs::create_dir_all(folder)?;
    let file = folder.join("crash.log");
    if fs::metadata(&file).is_ok_and(|meta| meta.len() > LIMIT) {
        rotate(folder)?;
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |time| time.as_secs());
    let mut out = fs::OpenOptions::new().create(true).append(true).open(file)?;
    writeln!(out, "[{stamp}] v{} {text}", env!("CARGO_PKG_VERSION"))
}

fn rotate(folder: &Path) -> std::io::Result<()> {
    let name = |index: usize| folder.join(if index == 0 { "crash.log".to_owned() } else { format!("crash.{index}.log") });
    let _ = fs::remove_file(name(KEEP));
    for index in (0..KEEP).rev() {
        if name(index).exists() {
            fs::rename(name(index), name(index + 1))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rotates_and_keeps_three_old_logs() {
        let dir = tempfile::tempdir().unwrap();
        for round in 0..6 {
            fs::write(dir.path().join("crash.log"), vec![b'x'; LIMIT as usize + 1]).unwrap();
            append(dir.path(), &format!("round {round}")).unwrap();
        }
        let current = fs::read_to_string(dir.path().join("crash.log")).unwrap();
        assert!(current.contains("round 5") && current.len() < 200);
        for index in 1..=KEEP {
            assert!(dir.path().join(format!("crash.{index}.log")).exists());
        }
        assert!(!dir.path().join(format!("crash.{}.log", KEEP + 1)).exists());
    }
}
