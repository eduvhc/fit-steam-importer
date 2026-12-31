//! The app log: `tracing` events from Fit's own code, written to a daily file in the logs folder
//! (next to crash.log), keeping a week. Report a problem attaches the newest file, redacted.
use std::path::{Path, PathBuf};
use tracing_subscriber::{
    filter::{LevelFilter, Targets},
    layer::SubscriberExt,
    util::SubscriberInitExt,
};

pub const PREFIX: &str = "fit";
pub const SUFFIX: &str = "log";
const KEEP: usize = 7;

/// Starts the file log. Does nothing when the folder is not available or a logger is already set.
pub fn install() {
    let Some(folder) = crate::crashlog::folder() else { return };
    if std::fs::create_dir_all(&folder).is_err() {
        return;
    }
    let Ok(appender) = tracing_appender::rolling::RollingFileAppender::builder()
        .rotation(tracing_appender::rolling::Rotation::DAILY)
        .filename_prefix(PREFIX)
        .filename_suffix(SUFFIX)
        .max_log_files(KEEP)
        .build(&folder)
    else {
        return;
    };
    let layer = tracing_subscriber::fmt::layer().with_writer(appender).with_ansi(false).with_target(false);
    let only_fit = Targets::new().with_target("fit", LevelFilter::INFO);
    if tracing_subscriber::registry().with(layer).with(only_fit).try_init().is_ok() {
        tracing::info!("Fit Steam Importer {} started", env!("CARGO_PKG_VERSION"));
    }
}

/// The newest log file in `folder` (names sort by date: fit.2026-12-09.log).
pub fn newest(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.file_name().and_then(|name| name.to_str()).is_some_and(|name| name.starts_with(&format!("{PREFIX}.")) && name.ends_with(&format!(".{SUFFIX}"))))
        .max()
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_newest_daily_file_is_picked() {
        let dir = tempfile::tempdir().unwrap();
        for name in ["fit.2026-12-07.log", "fit.2026-12-09.log", "fit.2026-12-08.log", "crash.log", "fitness.txt"] {
            std::fs::write(dir.path().join(name), "x").unwrap();
        }
        assert_eq!(super::newest(dir.path()).unwrap().file_name().unwrap(), "fit.2026-12-09.log");
        assert!(super::newest(&dir.path().join("missing")).is_none());
    }
}
