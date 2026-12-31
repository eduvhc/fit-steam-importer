use crate::Result;
use crate::Text;
use serde_json::Value;
use std::{io::Read, path::Path, time::Duration};

pub const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
pub const MAX_BODY: u64 = 16 * 1024 * 1024;

pub fn write_bytes(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> std::io::Result<()> {
    write_atomic(path.as_ref(), bytes.as_ref()).map_err(std::io::Error::other)
}

pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    use std::io::Write;
    let folder = path.parent().filter(|folder| !folder.as_os_str().is_empty()).ok_or_else(|| format!("{} has no parent folder.", path.display()))?;
    std::fs::create_dir_all(folder).map_err(|error| format!("Could not create {}: {error}", folder.display()))?;
    let mut temporary = tempfile::NamedTempFile::new_in(folder).text()?;
    temporary.write_all(bytes).text()?;
    temporary.as_file().sync_all().text()?;
    temporary.persist(path).map_err(|error| format!("Could not save {}: {}", path.display(), error.error))?;
    Ok(())
}

pub struct Response {
    pub status: u16,
    pub body: Vec<u8>,
}

impl Response {
    pub fn success(self) -> Result<Vec<u8>> {
        if (200..300).contains(&self.status) { Ok(self.body) } else { Err(format!("HTTP status {}", self.status).into()) }
    }

    pub fn json(self) -> Result<Value> {
        serde_json::from_slice(&self.success()?).text()
    }
}

pub trait Web: Send + Sync {
    fn get(&self, url: &str, query: &[(&str, String)], headers: &[(&str, String)]) -> Result<Response>;
}

pub struct HttpWeb {
    client: reqwest::blocking::Client,
}

impl HttpWeb {
    pub fn new() -> Result<Self> {
        let client = reqwest::blocking::Client::builder().connect_timeout(CONNECT_TIMEOUT).timeout(REQUEST_TIMEOUT).user_agent("FitSteamImporter/1.0").build().text()?;
        Ok(Self { client })
    }
}

impl Web for HttpWeb {
    fn get(&self, url: &str, query: &[(&str, String)], headers: &[(&str, String)]) -> Result<Response> {
        let mut request = self.client.get(url).query(query);
        for (name, value) in headers {
            request = request.header(*name, value);
        }
        let response = request.send().text()?;
        if response.content_length().is_some_and(|bytes| bytes > MAX_BODY) {
            return Err("response is larger than 16 MB".into());
        }
        let status = response.status().as_u16();
        let mut body = Vec::new();
        response.take(MAX_BODY + 1).read_to_end(&mut body).text()?;
        if body.len() as u64 > MAX_BODY {
            return Err("response is larger than 16 MB".into());
        }
        Ok(Response { status, body })
    }
}

pub trait Vault: Send + Sync {
    fn load(&self, target: &str) -> Option<(String, String)>;
    fn save(&self, target: &str, username: &str, secret: &str) -> Result<()>;
    fn delete(&self, target: &str) -> Result<()>;
}

pub struct HostVault;

impl Vault for HostVault {
    fn load(&self, target: &str) -> Option<(String, String)> {
        crate::credentials::load_from(target)
    }
    fn save(&self, target: &str, username: &str, secret: &str) -> Result<()> {
        crate::credentials::save_to(target, username, secret)
    }
    fn delete(&self, target: &str) -> Result<()> {
        crate::credentials::delete_from(target)
    }
}

pub trait Processes: Send + Sync {
    fn is_running(&self, image: &str) -> Result<bool>;
    fn pids(&self) -> Result<Vec<String>>;
    fn start(&self, program: &Path, args: &[&str]) -> Result<()>;
}

pub struct HostProcesses;

#[cfg(windows)]
fn tasklist(filter: Option<&str>) -> Result<String> {
    let mut command = crate::steam::hidden("tasklist.exe");
    if let Some(filter) = filter {
        command.args(["/FI", filter]);
    }
    let output = command.args(["/FO", "CSV", "/NH"]).output().text()?;
    if !output.status.success() {
        return Err("Could not list running programs.".into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

impl Processes for HostProcesses {
    #[cfg(not(windows))]
    fn is_running(&self, image: &str) -> Result<bool> {
        crate::platform::processes::running(image)
    }
    #[cfg(not(windows))]
    fn pids(&self) -> Result<Vec<String>> {
        crate::platform::processes::pids()
    }
    #[cfg(windows)]
    fn is_running(&self, image: &str) -> Result<bool> {
        let wanted = format!("\"{}\"", image.to_ascii_lowercase());
        Ok(tasklist(Some(&format!("IMAGENAME eq {image}")))?.lines().any(|line| line.to_ascii_lowercase().starts_with(&wanted)))
    }

    #[cfg(windows)]
    fn pids(&self) -> Result<Vec<String>> {
        Ok(tasklist(None)?.lines().filter_map(|line| line.split("\",\"").nth(1).map(str::to_owned)).collect())
    }

    fn start(&self, program: &Path, args: &[&str]) -> Result<()> {
        crate::steam::hidden(program)
            .args(args)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()
            .map(|_| ())
            .map_err(|error| format!("Could not start {}: {error}", program.display()).into())
    }
}

pub trait Request {
    fn request(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value>;
}

pub trait Vibepollo: Send + Sync {
    fn signed_in(&self) -> bool;
    fn connect(&self) -> Result<Box<dyn Request>>;
}

pub struct StoredVibepollo {
    pub vault: std::sync::Arc<dyn Vault>,
}

impl Vibepollo for StoredVibepollo {
    fn signed_in(&self) -> bool {
        self.vault.load(crate::credentials::TARGET).is_some()
    }

    fn connect(&self) -> Result<Box<dyn Request>> {
        let (username, password) = self.vault.load(crate::credentials::TARGET).ok_or(crate::vibepollo::SIGN_IN)?;
        Ok(Box::new(crate::vibepollo::Api::sign_in(crate::vibepollo::Api::BASE, &username, &password)?))
    }
}

pub trait SteamFinder: Send + Sync {
    fn locate(&self) -> Result<crate::steam::Steam>;
}

pub struct HostSteam;

impl SteamFinder for HostSteam {
    fn locate(&self) -> Result<crate::steam::Steam> {
        crate::steam::Steam::locate()
    }
}

pub trait Deck: Send + Sync {
    fn connect(&self, user: &str, host: &str) -> Result<Box<dyn crate::deck::Files + Send>>;
}

pub struct SshDeck;

impl Deck for SshDeck {
    fn connect(&self, user: &str, host: &str) -> Result<Box<dyn crate::deck::Files + Send>> {
        Ok(Box::new(crate::deck::Ssh::new(user, host)?))
    }
}
