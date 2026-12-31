use crate::{
    Result,
    system::{Deck, Processes, Request, Response, SteamFinder, Vault, Vibepollo, Web},
};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
};

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[derive(Default)]
pub struct FakeProcesses {
    pub running: Mutex<BTreeSet<String>>,
    pub pids: Mutex<Vec<String>>,
    pub started: Mutex<Vec<String>>,
}

impl FakeProcesses {
    pub fn with_running(images: &[&str]) -> Self {
        let fake = Self::default();
        locked(&fake.running).extend(images.iter().map(|image| image.to_ascii_lowercase()));
        fake
    }

    pub fn started(&self) -> Vec<String> {
        locked(&self.started).clone()
    }
}

impl Processes for FakeProcesses {
    fn is_running(&self, image: &str) -> Result<bool> {
        Ok(locked(&self.running).contains(&image.to_ascii_lowercase()))
    }

    fn pids(&self) -> Result<Vec<String>> {
        Ok(locked(&self.pids).clone())
    }

    fn start(&self, program: &Path, args: &[&str]) -> Result<()> {
        let image = program.file_name().map_or_default(|name| name.to_string_lossy().to_ascii_lowercase());
        let image = match image.as_str() {
            "steam" | "steam.sh" | "steam_osx" => "steam.exe".into(),
            _ => image,
        };
        locked(&self.started).push(format!("{image} {}", args.join(" ")).trim().to_owned());
        let mut running = locked(&self.running);
        if args.contains(&"-shutdown") {
            running.remove(&image);
        } else {
            running.insert(image);
        }
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeVault {
    pub entries: Mutex<HashMap<String, (String, String)>>,
}

impl FakeVault {
    pub fn with(target: &str, username: &str, secret: &str) -> Self {
        let vault = Self::default();
        locked(&vault.entries).insert(target.into(), (username.into(), secret.into()));
        vault
    }
}

impl Vault for FakeVault {
    fn load(&self, target: &str) -> Option<(String, String)> {
        locked(&self.entries).get(target).cloned()
    }
    fn save(&self, target: &str, username: &str, secret: &str) -> Result<()> {
        locked(&self.entries).insert(target.into(), (username.into(), secret.into()));
        Ok(())
    }
    fn delete(&self, target: &str) -> Result<()> {
        locked(&self.entries).remove(target);
        Ok(())
    }
}

#[derive(Default)]
pub struct FakeWeb {
    routes: Mutex<Vec<(String, u16, Vec<u8>)>>,
    pub requests: Mutex<Vec<String>>,
    /// Chaos: `Some(None)` means no network at all, `Some(Some(status))` answers every request with that status.
    pub outage: Mutex<Option<Option<u16>>>,
}

impl FakeWeb {
    pub fn route(&self, pattern: &str, status: u16, body: impl Into<Vec<u8>>) -> &Self {
        locked(&self.routes).push((pattern.into(), status, body.into()));
        self
    }

    pub fn json(&self, pattern: &str, value: &Value) -> &Self {
        self.route(pattern, 200, value.to_string())
    }

    pub fn requests(&self) -> Vec<String> {
        locked(&self.requests).clone()
    }

    pub fn go_offline(&self) {
        *locked(&self.outage) = Some(None);
    }
    pub fn answer_all(&self, status: u16) {
        *locked(&self.outage) = Some(Some(status));
    }
}

impl Web for FakeWeb {
    fn get(&self, url: &str, query: &[(&str, String)], _headers: &[(&str, String)]) -> Result<Response> {
        let pairs: Vec<String> = query.iter().map(|(name, value)| format!("{name}={value}")).collect();
        let key = if pairs.is_empty() { url.to_owned() } else { format!("{url}?{}", pairs.join("&")) };
        locked(&self.requests).push(key.clone());
        match *locked(&self.outage) {
            Some(None) => return Err(format!("error sending request for url ({url}): dns error: No such host is known. (os error 11001)").into()),
            Some(Some(status)) => return Ok(Response { status, body: b"<html>Too Many Requests</html>".to_vec() }),
            None => {}
        }
        let routes = locked(&self.routes);
        let found = routes.iter().filter(|(pattern, _, _)| key.contains(pattern.as_str())).max_by_key(|(pattern, _, _)| pattern.len());
        Ok(found.map_or(Response { status: 404, body: Vec::new() }, |(_, status, body)| Response { status: *status, body: body.clone() }))
    }
}

#[derive(Default)]
pub struct VibepolloServer {
    pub apps: Vec<Value>,
    pub clients: Vec<Value>,
    pub log: Vec<String>,
    next: u32,
}

#[derive(Clone, Default)]
pub struct FakeVibepollo {
    pub server: Arc<Mutex<VibepolloServer>>,
    pub signed_out: bool,
    /// Chaos: every request fails with this error (Vibepollo down, password refused).
    pub failure: Arc<Mutex<Option<String>>>,
    /// Chaos: the API answers with something that is not its usual JSON.
    pub garbage: Arc<Mutex<bool>>,
}

impl FakeVibepollo {
    pub fn with(apps: Vec<Value>, clients: Vec<Value>) -> Self {
        let fake = Self::default();
        {
            let mut server = locked(&fake.server);
            server.apps = apps;
            server.clients = clients;
        }
        fake
    }

    pub fn apps(&self) -> Vec<Value> {
        locked(&self.server).apps.clone()
    }
    pub fn clients(&self) -> Vec<Value> {
        locked(&self.server).clients.clone()
    }
    pub fn log(&self) -> Vec<String> {
        locked(&self.server).log.clone()
    }
    pub fn fail_with(&self, error: &str) {
        *locked(&self.failure) = Some(error.into());
    }
    pub fn answer_garbage(&self) {
        *locked(&self.garbage) = true;
    }
    pub fn writes(&self) -> Vec<String> {
        self.log().into_iter().filter(|line| !line.starts_with("GET ")).collect()
    }
}

impl Vibepollo for FakeVibepollo {
    fn signed_in(&self) -> bool {
        !self.signed_out
    }

    fn connect(&self) -> Result<Box<dyn Request>> {
        if self.signed_out {
            return Err(crate::vibepollo::SIGN_IN.into());
        }
        Ok(Box::new(self.clone()))
    }
}

impl Request for FakeVibepollo {
    fn request(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        if let Some(error) = locked(&self.failure).clone() {
            return Err(error.into());
        }
        if *locked(&self.garbage) {
            return Ok(json!("<html><body>502 Bad Gateway</body></html>"));
        }
        let mut server = locked(&self.server);
        server.log.push(format!("{method} {path}"));
        let body = body.cloned().unwrap_or(Value::Null);
        match (method, path) {
            ("GET", "/api/apps") => Ok(json!({"apps": server.apps})),
            ("POST", "/api/apps") => {
                let mut entry = body;
                let index = entry["index"].as_i64().unwrap_or(-1);
                if let Some(object) = entry.as_object_mut() {
                    object.remove("index");
                }
                if index >= 0 && (index as usize) < server.apps.len() {
                    let slot = index as usize;
                    if entry["uuid"].is_null() {
                        entry["uuid"] = server.apps[slot]["uuid"].clone();
                    }
                    server.apps[slot] = entry;
                } else {
                    server.next += 1;
                    if entry["uuid"].is_null() {
                        entry["uuid"] = json!(format!("NEW-{}", server.next));
                    }
                    server.apps.push(entry);
                }
                Ok(json!({"status": true}))
            }
            ("DELETE", path) if path.starts_with("/api/apps/") => {
                let uuid = &path["/api/apps/".len()..];
                server.apps.retain(|app| app["uuid"] != uuid);
                Ok(json!({"status": true}))
            }
            ("GET", "/api/clients/list") => Ok(json!({"status": true, "named_certs": server.clients})),
            ("POST", "/api/clients/update") => {
                let uuid = body["uuid"].clone();
                let slot = server.clients.iter_mut().find(|client| client["uuid"] == uuid).ok_or("Unknown client.")?;
                let keep = slot.clone();
                *slot = body;
                for field in ["connected", "last_seen"] {
                    slot[field] = keep[field].clone();
                }
                Ok(json!({"status": true}))
            }
            ("POST", "/api/clients/unpair") => {
                let uuid = body["uuid"].clone();
                server.clients.retain(|client| client["uuid"] != uuid);
                Ok(json!({"status": true}))
            }
            _ => Ok(json!({"status": true})),
        }
    }
}

pub struct FixedSteam {
    pub root: PathBuf,
    pub account: u32,
    pub processes: Arc<FakeProcesses>,
}

impl SteamFinder for FixedSteam {
    fn locate(&self) -> Result<crate::steam::Steam> {
        Ok(crate::steam::Steam::at(self.root.clone(), self.account, self.processes.clone()))
    }
}

/// Chaos: Steam is not installed on this PC.
pub struct MissingSteam;

impl SteamFinder for MissingSteam {
    fn locate(&self) -> Result<crate::steam::Steam> {
        Err("Steam was not found in the registry.".into())
    }
}

#[derive(Clone, Default)]
pub struct FakeDeck {
    pub files: Arc<Mutex<BTreeMap<String, Vec<u8>>>>,
    pub commands: Arc<Mutex<Vec<String>>>,
    pub failure: Arc<Mutex<Option<String>>>,
    pub game_running: Arc<Mutex<bool>>,
    /// Chaos: after this many good writes, every write fails with the error (disk full, cable pulled).
    pub write_budget: Arc<Mutex<Option<(usize, String)>>>,
    /// Free space reported by df, in KB. `None` means plenty.
    pub free_kb: Arc<Mutex<Option<u64>>>,
}

impl FakeDeck {
    pub fn fail_with(&self, error: &str) {
        *locked(&self.failure) = Some(error.into());
    }
    pub fn run_game(&self, running: bool) {
        *locked(&self.game_running) = running;
    }
    pub fn fail_writes_after(&self, writes: usize, error: &str) {
        *locked(&self.write_budget) = Some((writes, error.into()));
    }
    pub fn heal(&self) {
        *locked(&self.failure) = None;
        *locked(&self.write_budget) = None;
    }
    pub fn set_free_kb(&self, kb: u64) {
        *locked(&self.free_kb) = Some(kb);
    }

    fn check(&self) -> Result<()> {
        match locked(&self.failure).clone() {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }

    pub fn signed_in(user: &str, host: &str) -> Self {
        let deck = Self::default();
        locked(&deck.files).insert(format!(".local/share/Steam/userdata/{user}/config/localconfig.vdf"), b"\"UserLocalConfigStore\"{}".to_vec());
        let conf = format!("[hosts]\n1\\hostname={host}\n");
        locked(&deck.files).insert(".var/app/com.moonlight_stream.Moonlight/config/Moonlight Game Streaming Project/Moonlight.conf".into(), conf.into_bytes());
        deck
    }

    pub fn file(&self, path: &str) -> Option<Vec<u8>> {
        locked(&self.files).get(path).cloned()
    }
    pub fn paths(&self) -> Vec<String> {
        locked(&self.files).keys().cloned().collect()
    }
    pub fn commands(&self) -> Vec<String> {
        locked(&self.commands).clone()
    }
}

impl crate::deck::Files for FakeDeck {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>> {
        self.check()?;
        Ok(locked(&self.files).get(path).cloned())
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Result<()> {
        self.check()?;
        if let Some((left, error)) = locked(&self.write_budget).as_mut() {
            if *left == 0 {
                return Err(error.clone().into());
            }
            *left -= 1;
        }
        locked(&self.files).insert(path.into(), bytes.to_vec());
        Ok(())
    }

    fn shell(&self, script: &str) -> Result<String> {
        self.check()?;
        locked(&self.commands).push(script.into());
        if script.starts_with("df ") {
            return Ok(locked(&self.free_kb).unwrap_or(50_000_000).to_string());
        }
        if script == crate::deck::GAME_RUNNING {
            return Ok(if *locked(&self.game_running) { "running" } else { "idle" }.into());
        }
        if script.starts_with("ls -t") {
            let files = locked(&self.files);
            let found = files.keys().find(|path| path.ends_with("/config/localconfig.vdf")).map(|path| format!("/home/deck/{path}\n"));
            return Ok(found.unwrap_or_default());
        }
        Ok(String::new())
    }
}

impl Deck for FakeDeck {
    fn connect(&self, _user: &str, _host: &str) -> Result<Box<dyn crate::deck::Files + Send>> {
        Ok(Box::new(self.clone()))
    }
}
