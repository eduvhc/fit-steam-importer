use crate::Text;
use crate::{steam::clean_path, Game, Result};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Write, path::{Path, PathBuf}, time::UNIX_EPOCH};

#[derive(Debug, Deserialize, Eq, PartialEq, Serialize, specta::Type)]
struct Fingerprint {
    size: u64,
    modified_ms: u64,
    working_directory: String,
    args: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    raw_options: Option<String>,
}

fn fingerprint(game: &Game) -> Result<Fingerprint> {
    let metadata = fs::metadata(&game.target).text()?;
    let modified = metadata.modified().text()?;
    let time = modified.duration_since(UNIX_EPOCH).text()?;
    let (args, raw_options) = match game.steam_options.as_deref() {
        None => (game.args.clone(), None),
        Some(options) if !options.contains('"') => (options.split_whitespace().map(str::to_owned).collect(), None),
        Some(options) => (Vec::new(), Some(options.to_owned())),
    };
    Ok(Fingerprint {
        size: metadata.len(),
        modified_ms: u64::try_from(time.as_millis()).text()?,
        working_directory: clean_path(&game.cwd),
        args,
        raw_options,
    })
}

pub struct History {
    file: PathBuf,
    approved: BTreeMap<String, Fingerprint>,
}

impl History {
    pub fn load(file: &Path) -> Result<Self> {
        let approved = match fs::read(file) {
            Ok(data) => serde_json::from_slice(&data).map_err(|error| format!("Could not read the previous launch tests: {error}"))?,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => BTreeMap::new(),
            Err(error) => return Err(error.into()),
        };
        Ok(Self { file: file.into(), approved })
    }

    pub fn passed(&self, game: &Game) -> bool {
        fingerprint(game).is_ok_and(|current| self.approved.get(&clean_path(&game.target)) == Some(&current))
    }

    pub fn remember(&mut self, game: &Game) -> Result<()> {
        self.approved.insert(clean_path(&game.target), fingerprint(game)?);
        self.save()
    }

    pub fn invalidate(&mut self, game: &Game) -> Result<()> {
        if self.approved.remove(&clean_path(&game.target)).is_some() { self.save()?; }
        Ok(())
    }

    fn save(&self) -> Result<()> {
        let directory = self.file.parent().ok_or("Launch test storage folder is missing.")?;
        fs::create_dir_all(directory).text()?;
        let mut temporary = tempfile::NamedTempFile::new_in(directory).text()?;
        serde_json::to_writer_pretty(&mut temporary, &self.approved).text()?;
        temporary.flush().text()?;
        temporary.persist(&self.file).text()?;
        Ok(())
    }
}
