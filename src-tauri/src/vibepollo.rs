use crate::Text;
use crate::{
    Game, Result, Shared,
    catalog::Catalog,
    event, log,
    steam::{Steam, clean_path},
    system::Request,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
};

pub const APPS: &str = r"C:\Program Files\Apollo\config\apps.json";
pub const ADDED: &str = "added";
pub const SYNCED: &str = "synced";

/// (display name, executable inside the folder, store name) for bundles that hold several games.
type Override = (&'static str, &'static str, &'static str);

const OVERRIDES: &[(&str, &[Override])] = &[
    (
        "GTA Trilogy The Definitive Edition",
        &[
            ("GTA III - Definitive Edition", r"GTA III - Definitive Edition\Gameface\Binaries\Win64\LibertyCity.exe", "Grand Theft Auto III Definitive Edition"),
            ("GTA Vice City - Definitive Edition", r"GTA Vice City - Definitive Edition\Gameface\Binaries\Win64\ViceCity.exe", "Grand Theft Auto Vice City Definitive Edition"),
            ("GTA San Andreas - Definitive Edition", r"GTA San Andreas - Definitive Edition\Gameface\Binaries\Win64\SanAndreas.exe", "Grand Theft Auto San Andreas Definitive Edition"),
        ],
    ),
    ("Grand Theft Auto IV - The Complete Edition", &[("Grand Theft Auto IV", "GTAIV.exe", "Grand Theft Auto IV The Complete Edition")]),
    ("METAL GEAR SOLID DELTA", &[("METAL GEAR SOLID DELTA", "MGSDelta.exe", "METAL GEAR SOLID Δ: SNAKE EATER")]),
    ("Stellar Blade", &[("Stellar Blade", r"SB\Binaries\Win64\SB-Win64-Shipping.exe", "Stellar Blade")]),
    ("AC Black Flag Resynced", &[("AC Black Flag Resynced", "ACBlackFlag.exe", "Assassin's Creed IV Black Flag")]),
];

enum Art {
    File(PathBuf),
    Store(u32),
    Search(String),
}

enum Launch {
    Executable(PathBuf),
    Steam(u32),
}

struct Tile {
    name: String,
    launch: Launch,
    cwd: PathBuf,
    art: Vec<Art>,
}

impl Tile {
    fn entry(&self, image: String) -> Value {
        let (cmd, wait_all) = match &self.launch {
            Launch::Executable(target) => (format!("\"{}\"", target.display()), true),
            Launch::Steam(id) => (format!("cmd /c start \"\" steam://rungameid/{id}"), false),
        };
        json!({
            "name": self.name,
            "cmd": cmd,
            "working-dir": self.cwd.to_string_lossy(),
            "image-path": image,
            "elevated": false,
            "auto-detach": true,
            "wait-all": wait_all,
            "exit-timeout": 5,
            "virtual-display": true,
            "terminate-on-pause": false,
        })
    }

    fn matches(&self, app: &Value) -> bool {
        let named = app["name"].as_str().is_some_and(|name| name.eq_ignore_ascii_case(&self.name));
        named
            || match &self.launch {
                Launch::Steam(id) => launches_steam_id(app, *id),
                Launch::Executable(target) => app["cmd"].as_str().is_some_and(|cmd| clean_path(Path::new(cmd.trim().trim_matches('"'))) == clean_path(target)),
            }
    }
}

fn launches_steam_id(app: &Value, id: u32) -> bool {
    let id = id.to_string();
    app["steam-id"].as_str() == Some(id.as_str())
        || app["cmd"].as_str().is_some_and(|cmd| cmd.split("rungameid/").skip(1).any(|rest| rest.chars().take_while(char::is_ascii_digit).collect::<String>() == id))
}

fn managed(app: &Value) -> bool {
    app.get("steam-managed").is_some_and(|value| !value.is_null())
}

fn tiles(game: &Game, root: &Path, grid: &Path, steam: Option<&Steam>, existing_only: bool) -> Vec<Tile> {
    if let Some(id) = game.app_id {
        let mut art: Vec<Art> = steam.and_then(|steam| steam.library_cover(id)).map(Art::File).into_iter().collect();
        art.push(Art::Store(id));
        return vec![Tile { name: game.name.clone(), launch: Launch::Steam(id), cwd: game.cwd.clone(), art }];
    }
    let top = game.folder.strip_prefix(root).ok().and_then(|relative| relative.components().next()).map(|part| root.join(part));
    if let Some((top, (_, entries))) = top.and_then(|top| OVERRIDES.iter().find(|(name, _)| top.file_name().is_some_and(|folder| folder.eq_ignore_ascii_case(name))).map(|found| (top, found))) {
        let chosen: Vec<Tile> = entries
            .iter()
            .map(|(name, exe, search)| (name, top.join(exe), search))
            .filter(|(_, target, _)| (!existing_only || target.is_file()) && target.starts_with(&game.folder))
            .map(|(name, target, search)| Tile { name: (*name).into(), cwd: target.parent().unwrap_or(&top).to_owned(), launch: Launch::Executable(target), art: vec![Art::Search((*search).into())] })
            .collect();
        if !chosen.is_empty() {
            return chosen;
        }
    }
    if game.target.as_os_str().is_empty() || (existing_only && !game.target.is_file()) {
        return Vec::new();
    }
    let cwd = if game.cwd.is_dir() { game.cwd.clone() } else { game.target.parent().unwrap_or(&game.folder).to_owned() };
    let mut art: Vec<Art> = game.shortcut_id.and_then(|id| crate::catalog::grid_art(grid, &format!("{id}p"))).map(Art::File).into_iter().collect();
    art.push(game.store_id.map_or_else(|| Art::Search(game.name.clone()), Art::Store));
    vec![Tile { name: game.name.clone(), launch: Launch::Executable(game.target.clone()), cwd, art }]
}

pub fn matching_game<'a>(app: &Value, games: &'a [Game], root: &Path) -> Option<&'a Game> {
    games.iter().find(|game| tiles(game, root, Path::new(""), None, false).iter().any(|tile| tile.matches(app)))
}

pub fn launches_steam(app: &Value) -> bool {
    managed(app) || app["cmd"].as_str().is_some_and(|cmd| cmd.contains("rungameid/"))
}

pub fn status(apps: &Value, game: &Game, root: &Path) -> Option<&'static str> {
    let list = apps["apps"].as_array()?;
    let tiles = tiles(game, root, Path::new(""), None, false);
    let found: Vec<&Value> = list.iter().filter(|app| tiles.iter().any(|tile| tile.matches(app))).collect();
    if found.iter().any(|app| managed(app)) {
        Some(SYNCED)
    } else if found.is_empty() {
        None
    } else {
        Some(ADDED)
    }
}

fn read_apps(file: &Path) -> Result<Value> {
    let original = fs::read(file).map_err(|error| format!("Could not read Vibepollo apps.json: {error}"))?;
    serde_json::from_slice(&original).map_err(|error| format!("Vibepollo apps.json is not valid JSON: {error}").into())
}

fn cover(tile: &Tile, covers: &Path, steam: &Steam, catalog: &Catalog) -> Result<(PathBuf, Option<crate::covers::Chosen>)> {
    let file_name: String = tile.name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect();
    let png = covers.join(format!("{}.png", file_name.trim()));
    if fs::read(&png).is_ok_and(|bytes| bytes.len() <= crate::covers::max_png() && crate::covers::check_png(&bytes).is_ok()) {
        return Ok((png, None));
    }
    let mut sources: Vec<crate::covers::Source> = Vec::new();
    for source in &tile.art {
        match source {
            Art::File(file) => {
                let file = file.clone();
                sources.push((file.display().to_string(), Box::new(move || fs::read(&file).text())));
            }
            Art::Store(id) => sources.extend(crate::covers::steam_sources(Some(steam), catalog, *id)),
            Art::Search(term) => {
                if let Ok(id) = catalog.search(term) {
                    sources.extend(crate::covers::steam_sources(Some(steam), catalog, id));
                }
            }
        }
    }
    let chosen = crate::covers::choose(sources, &tile.name)?;
    fs::create_dir_all(covers).text()?;
    crate::system::write_bytes(&png, &chosen.png).text()?;
    Ok((png, Some(chosen)))
}
#[derive(Debug, PartialEq)]
enum Step {
    Save(Value),
    Delete(String),
}

fn plan(apps: &[Value], tiles: &[Tile], entries: &[Value]) -> Vec<Step> {
    let mut steps = Vec::new();
    for (position, tile) in tiles.iter().enumerate() {
        let owned: Vec<(usize, &Value)> = apps.iter().enumerate().filter(|(_, app)| !managed(app) && tile.matches(app)).collect();
        let mut stale = owned.iter();
        if let Some(entry) = entries.get(position) {
            let mut entry = entry.clone();
            match stale.next() {
                Some((index, app)) => {
                    entry["index"] = json!(index);
                    if let Some(uuid) = app["uuid"].as_str() {
                        entry["uuid"] = json!(uuid);
                    }
                }
                None => entry["index"] = json!(-1),
            }
            steps.push(Step::Save(entry));
        }
        steps.extend(stale.filter_map(|(_, app)| app["uuid"].as_str()).map(|uuid| Step::Delete(uuid.to_owned())));
    }
    steps
}

pub struct Api {
    http: reqwest::blocking::Client,
    base: String,
    cookies: String,
    csrf: String,
}

fn local_base(base: &str) -> bool {
    ["https://localhost:", "http://127.0.0.1:", "https://127.0.0.1:"].iter().any(|prefix| base.starts_with(prefix))
}

impl Api {
    pub const BASE: &'static str = "https://localhost:47990";

    pub fn sign_in(base: &str, username: &str, password: &str) -> Result<Self> {
        if !local_base(base) {
            return Err("Vibepollo must run on this PC.".into());
        }
        let http = reqwest::blocking::Client::builder().danger_accept_invalid_certs(true).timeout(std::time::Duration::from_secs(15)).build().text()?;
        let mut api = Self { http, base: base.trim_end_matches('/').to_owned(), cookies: String::new(), csrf: String::new() };
        api.refresh_csrf()?;
        let response = api.send(reqwest::Method::POST, "/api/auth/login", Some(&json!({"username": username, "password": password, "remember_me": false})))?;
        if !response.0.is_success() || response.1["status"] != true {
            return Err(response.1["error"].as_str().map_or_else(|| "Vibepollo rejected the sign-in.".to_owned(), |error| format!("Vibepollo sign-in failed: {error}")).into());
        }
        api.refresh_csrf()?;
        Ok(api)
    }

    pub fn stored() -> Result<Self> {
        let (username, password) = crate::credentials::load().ok_or(SIGN_IN)?;
        Self::sign_in(Self::BASE, &username, &password)
    }

    fn keep_cookies(&mut self, headers: &reqwest::header::HeaderMap) {
        for value in headers.get_all(reqwest::header::SET_COOKIE) {
            let Some(pair) = value.to_str().ok().and_then(|cookie| cookie.split(';').next()) else { continue };
            let Some((name, _)) = pair.split_once('=') else { continue };
            let mut kept: Vec<String> = self.cookies.split("; ").filter(|cookie| !cookie.is_empty() && !cookie.starts_with(&format!("{name}="))).map(str::to_owned).collect();
            kept.push(pair.trim().to_owned());
            self.cookies = kept.join("; ");
        }
    }

    fn send(&mut self, method: reqwest::Method, path: &str, body: Option<&Value>) -> Result<(reqwest::StatusCode, Value)> {
        let mut request = self.http.request(method, format!("{}{path}", self.base)).header("X-Requested-With", "XMLHttpRequest");
        if !self.cookies.is_empty() {
            request = request.header(reqwest::header::COOKIE, &self.cookies);
        }
        if !self.csrf.is_empty() {
            request = request.header("X-CSRF-Token", &self.csrf);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().map_err(|error| format!("Could not reach Vibepollo: {error}"))?;
        self.keep_cookies(response.headers());
        let status = response.status();
        let data = response.json().unwrap_or(Value::Null);
        Ok((status, data))
    }

    fn refresh_csrf(&mut self) -> Result<()> {
        let (status, data) = self.send(reqwest::Method::GET, "/api/csrf-token", None)?;
        self.csrf = data["csrf_token"].as_str().filter(|_| status.is_success()).ok_or("Vibepollo did not provide a CSRF token.")?.to_owned();
        Ok(())
    }

    pub fn apps(&mut self) -> Result<Value> {
        apps(self)
    }
}

impl Request for Api {
    fn request(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        let method = reqwest::Method::from_bytes(method.as_bytes()).text()?;
        let (status, data) = self.send(method, path, body)?;
        if status == reqwest::StatusCode::UNAUTHORIZED {
            return Err(SIGN_IN.into());
        }
        if !status.is_success() || data["status"] == false {
            return Err(format!("Vibepollo returned {status}: {}", data["error"].as_str().unwrap_or("request failed")).into());
        }
        Ok(data)
    }
}

pub fn apps(api: &mut dyn Request) -> Result<Value> {
    let data = api.request("GET", "/api/apps", None)?;
    if !data["apps"].is_array() {
        return Err("Vibepollo returned an unexpected app list.".into());
    }
    Ok(data)
}

fn apply(api: &mut dyn Request, step: &Step) -> Result<()> {
    match step {
        Step::Save(entry) => api.request("POST", "/api/apps", Some(entry)).map(|_| ()),
        Step::Delete(uuid) => {
            let path = format!("/api/apps/{}", uuid.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-').then_some(uuid.as_str()).ok_or("Invalid app ID.")?);
            api.request("DELETE", &path, None).map(|_| ())
        }
    }
}

pub const SIGN_IN: &str = "Sign in to Vibepollo to change its apps.";

/// Where the library lives on this PC; every Vibepollo change and cover repair needs all of it.
#[derive(Clone, Copy)]
pub struct Library<'a> {
    pub root: &'a Path,
    pub steam: &'a Steam,
    pub catalog: &'a Catalog,
    pub state: &'a Shared,
}

pub fn change(api: &mut dyn Request, games: &[Game], add: bool, library: Library<'_>, grid: &Path) -> Result<usize> {
    let Library { root, steam, catalog, state } = library;
    let mut document = apps(api)?;
    let mut changed = 0;
    let covers = root.join("_covers");
    for game in games {
        match status(&document, game, root) {
            Some(SYNCED) => {
                log(state, format!("Vibepollo · {} is managed by Vibepollo's Steam sync", game.name));
                continue;
            }
            Some(_) if add => continue,
            None if !add => continue,
            _ => {}
        }
        let tiles = tiles(game, root, grid, Some(steam), true);
        if tiles.is_empty() {
            event(state, "skipped", Some(game), "Not added to Vibepollo", "No launcher was found for this game.");
            continue;
        }
        let entries: Vec<Value> = if add {
            tiles
                .iter()
                .map(|tile| {
                    let image = match cover(tile, &covers, steam, catalog) {
                        Ok((path, chosen)) => {
                            if let Some(chosen) = chosen {
                                event(state, "cover", Some(game), format!("Saved cover for {}", tile.name), describe(&chosen, &path));
                            }
                            path.to_string_lossy().into_owned()
                        }
                        Err(error) => {
                            event(state, "warning", Some(game), format!("No cover for {}", tile.name), error);
                            String::new()
                        }
                    };
                    tile.entry(image)
                })
                .collect()
        } else {
            Vec::new()
        };
        let apps = document["apps"].as_array().cloned().unwrap_or_default();
        for step in plan(&apps, &tiles, &entries) {
            if let Step::Delete(uuid) = &step
                && let Some(app) = apps.iter().find(|app| app["uuid"].as_str() == Some(uuid.as_str()))
            {
                crate::undo::keep_app(state, app.clone());
            }
            apply(api, &step)?;
            document = self::apps(api)?;
        }
        if add {
            event(state, "vibepollo-added", Some(game), "Added to Vibepollo", format!("{} tile(s) saved through the Vibepollo web API.", tiles.len()));
        } else {
            event(state, "vibepollo-removed", Some(game), "Removed from Vibepollo", "The tile was deleted through the Vibepollo web API.");
        }
        changed += 1;
    }
    Ok(changed)
}

pub const MOONLIGHT: &str = "Moonlight keeps box art it already downloaded for each app. If a client still shows the old cover, clear its box-art cache or remove and re-add this PC in Moonlight.";

fn describe(chosen: &crate::covers::Chosen, path: &Path) -> String {
    let mut text = format!("From {}.\n{}", chosen.source, path.display());
    if !chosen.rejected.is_empty() {
        text.push_str(&format!("\nSkipped: {}", chosen.rejected.join("; ")));
    }
    text
}

fn steam_id(app: &Value) -> Option<u32> {
    app["steam-id"].as_str().and_then(|id| id.parse().ok()).or_else(|| app["steam-id"].as_u64().and_then(|id| u32::try_from(id).ok()))
}

pub fn bad_cover(app: &Value) -> Option<String> {
    let path = app["image-path"].as_str().unwrap_or("").trim();
    if path.is_empty() || path.starts_with("./assets") {
        return Some("Vibepollo has no cover for this game".into());
    }
    match fs::read(path) {
        Ok(bytes) => crate::covers::check_png(&bytes).err().map(|error| format!("Vibepollo's cover is unusable: {error}")),
        Err(_) => Some("Vibepollo's cover file is missing".into()),
    }
}

pub fn cover_problems(apps: &Value) -> Vec<(u32, String)> {
    apps["apps"].as_array().into_iter().flatten().filter(|app| managed(app)).filter_map(|app| Some((steam_id(app)?, bad_cover(app)?))).collect()
}

fn fixed_entry(app: &Value, index: usize, image: &Path) -> Value {
    let mut entry = app.clone();
    entry["image-path"] = json!(image.to_string_lossy().replace('\\', "/"));
    entry["index"] = json!(index);
    entry
}

pub fn repair_covers(api: &mut dyn Request, root: &Path, steam: &Steam, catalog: &Catalog, games: &[Game], force: bool, state: &Shared) -> Result<Vec<(u32, String)>> {
    repair_some(api, Library { root, steam, catalog, state }, games, force, None)
}

pub fn repair_game_cover(api: &mut dyn Request, root: &Path, steam: &Steam, catalog: &Catalog, games: &[Game], game: &Game, state: &Shared) -> Result<Vec<(u32, String)>> {
    repair_some(api, Library { root, steam, catalog, state }, games, false, Some(game))
}

fn belongs_to(app: &Value, game: &Game, root: &Path) -> bool {
    if managed(app) {
        return game.app_id.is_some() && steam_id(app) == game.app_id;
    }
    tiles(game, root, Path::new(""), None, false).iter().any(|tile| tile.matches(app))
}

pub fn game_cover_path(document: &Value, game: &Game, root: &Path) -> Option<PathBuf> {
    document["apps"].as_array()?.iter().filter(|app| belongs_to(app, game, root)).find_map(|app| app["image-path"].as_str().filter(|path| !path.is_empty()).map(PathBuf::from))
}

pub fn refresh_grid_capsule(grid: &Path, game: &Game, cover: &Path) -> Result<Option<PathBuf>> {
    let Some(id) = game.shortcut_id.filter(|_| game.app_id.is_none()) else { return Ok(None) };
    let healthy = crate::artwork::current(grid, id, crate::artwork::Kind::Capsule)
        .and_then(|file| fs::read(file).ok())
        .is_some_and(|bytes| crate::artwork::validate(crate::artwork::Kind::Capsule, &bytes).is_ok());
    if healthy {
        return Ok(None);
    }
    let bytes = fs::read(cover).text()?;
    crate::artwork::write(grid, id, crate::artwork::Kind::Capsule, &bytes).map(Some)
}

fn repair_some(api: &mut dyn Request, library: Library<'_>, games: &[Game], force: bool, only: Option<&Game>) -> Result<Vec<(u32, String)>> {
    let Library { root, steam, catalog, state } = library;
    let document = apps(api)?;
    let covers = root.join("_covers");
    let mut fixed = Vec::new();
    let mut problems = Vec::new();
    for (index, app) in document["apps"].as_array().into_iter().flatten().enumerate() {
        if only.is_some_and(|game| !belongs_to(app, game, root)) {
            continue;
        }
        if !managed(app) {
            if let Some(path) = app["image-path"].as_str().map(PathBuf::from).filter(|path| clean_path(path).starts_with(clean_path(&covers).as_str())) {
                let name = app["name"].as_str().unwrap_or("Vibepollo app");
                let result = (|| {
                    let bytes = fs::read(&path).unwrap_or_default();
                    let inspected = if force { Err(crate::AppError::from("Regenerated on request")) } else { crate::covers::inspect(&bytes) };
                    let detail = match inspected {
                        Ok((_, crate::covers::Shape::Portrait)) if bytes.len() <= crate::covers::max_png() && bytes.starts_with(b"\x89PNG") => return Ok(None),
                        Ok((image, shape)) => {
                            let png = crate::covers::png(&crate::covers::portrait(&image, shape))?;
                            crate::system::write_bytes(&path, &png).text()?;
                            format!("Re-encoded to {} KB (was {} KB).", png.len() / 1024, bytes.len() / 1024)
                        }
                        Err(reason) => {
                            let id = catalog.search(name).ok();
                            let chosen = match id {
                                Some(id) => crate::covers::steam_cover(Some(steam), catalog, id, name)?,
                                None => crate::covers::choose(Vec::new(), name)?,
                            };
                            crate::system::write_bytes(&path, &chosen.png).text()?;
                            format!("{reason}.\n{}", describe(&chosen, &path))
                        }
                    };
                    apply(api, &Step::Save(fixed_entry(app, index, &path)))?;
                    Ok::<_, String>(Some(detail))
                })();
                let game = games.iter().find(|game| tiles(game, root, Path::new(""), None, false).iter().any(|tile| tile.matches(app)));
                match result {
                    Ok(Some(detail)) => event(state, "cover", game, "Cover fixed", format!("{name}: {detail}\n{MOONLIGHT}")),
                    Ok(None) => {}
                    Err(error) => event(state, "warning", game, "Cover not fixed", format!("{name}: {error}")),
                }
            }
            continue;
        }
        let (Some(id), Some(reason)) = (steam_id(app), managed(app).then(|| bad_cover(app)).flatten()) else { continue };
        let name = app["name"].as_str().unwrap_or("Steam game");
        let game = games.iter().find(|game| game.app_id == Some(id));
        let png = covers.join(format!("steam_{id}.png"));
        let result = (|| {
            let reused = fs::read(&png).is_ok_and(|bytes| crate::covers::check_png(&bytes).is_ok());
            let detail = if reused {
                format!("Reused {}", png.display())
            } else {
                let chosen = crate::covers::steam_cover(Some(steam), catalog, id, name)?;
                fs::create_dir_all(&covers).text()?;
                crate::system::write_bytes(&png, &chosen.png).text()?;
                describe(&chosen, &png)
            };
            apply(api, &Step::Save(fixed_entry(app, index, &png)))?;
            Ok::<_, String>(detail)
        })();
        match result {
            Ok(detail) => {
                event(state, "cover", game, "Cover fixed", format!("{reason}.\n{detail}\n{MOONLIGHT}"));
                fixed.push(id);
            }
            Err(error) => problems.push((id, format!("{reason}. Fit could not replace it: {error}"))),
        }
    }
    if fixed.is_empty() {
        return Ok(problems);
    }
    if api.request("POST", "/api/steam/force_sync", Some(&json!({}))).is_ok() {
        std::thread::sleep(std::time::Duration::from_secs(8));
    }
    let synced_ok = |document: &Value, id: u32| document["apps"].as_array().into_iter().flatten().find(|app| steam_id(app) == Some(id) && managed(app)).is_some_and(|app| bad_cover(app).is_none());
    let after = apps(api)?;
    let reverted: Vec<u32> = fixed.into_iter().filter(|id| !synced_ok(&after, *id)).collect();
    let mut uploaded = Vec::new();
    for &id in &reverted {
        let game = games.iter().find(|game| game.app_id == Some(id));
        let title = after["apps"].as_array().into_iter().flatten().find(|app| steam_id(app) == Some(id)).and_then(|app| app["name"].as_str()).unwrap_or_default().to_owned();
        match catalog.igdb_cover_url(&title).and_then(|url| api.request("POST", "/api/covers/upload", Some(&json!({"key": format!("steam_{id}"), "url": url}))).map(|reply| (url, reply))) {
            Ok((url, reply)) => {
                log(state, format!("Vibepollo covers · uploaded {url} as steam_{id}: {reply}"));
                uploaded.push(id);
            }
            Err(error) => log(state, format!("Vibepollo covers · upload for {} failed: {error}", game.map_or("steam app", |game| game.name.as_str()))),
        }
    }
    if !uploaded.is_empty() && api.request("POST", "/api/steam/force_sync", Some(&json!({}))).is_ok() {
        std::thread::sleep(std::time::Duration::from_secs(8));
    }
    let after = apps(api)?;
    for id in reverted {
        let game = games.iter().find(|game| game.app_id == Some(id));
        if synced_ok(&after, id) {
            event(
                state,
                "cover",
                game,
                "Cover fixed",
                format!("Vibepollo's sync kept replacing the image path, so Fit replaced Vibepollo's own cached cover through /api/covers/upload.\n{MOONLIGHT}"),
            );
        } else {
            let issue = "Vibepollo's Steam sync put its own cover back. Fit re-applies the fix on every scan.".to_owned();
            event(state, "warning", game, "Cover reverted by Vibepollo", issue.clone());
            problems.push((id, issue));
        }
    }
    Ok(problems)
}

pub fn set_cover(game: &Game, bytes: &[u8], root: &Path) -> Result<String> {
    let (image, shape) = crate::covers::inspect(bytes)?;
    let png = crate::covers::png(&crate::covers::portrait(&image, shape))?;
    let mut api = Api::stored()?;
    let document = api.apps()?;
    let covers = root.join("_covers");
    let list = tiles(game, root, Path::new(""), None, false);
    let mut written = Vec::new();
    for (index, app) in document["apps"].as_array().into_iter().flatten().enumerate() {
        if !list.iter().any(|tile| tile.matches(app)) {
            continue;
        }
        let path = if managed(app) {
            covers.join(format!("steam_{}.png", steam_id(app).ok_or("Vibepollo app without a Steam id.")?))
        } else {
            app["image-path"]
                .as_str()
                .map(PathBuf::from)
                .filter(|path| clean_path(path).starts_with(clean_path(&covers).as_str()))
                .unwrap_or_else(|| covers.join(format!("{}.png", game.name.chars().filter(|c| !r#"\/:*?"<>|"#.contains(*c)).collect::<String>().trim())))
        };
        fs::create_dir_all(&covers).text()?;
        crate::system::write_bytes(&path, &png).text()?;
        apply(&mut api, &Step::Save(fixed_entry(app, index, &path)))?;
        written.push((managed(app), path));
    }
    if written.is_empty() {
        return Err("Vibepollo has no app for this game.".into());
    }
    let mut note = format!("Vibepollo cover updated ({} KB PNG). {MOONLIGHT}", png.len() / 1024);
    if written.iter().any(|(synced, _)| *synced) {
        if api.request("POST", "/api/steam/force_sync", Some(&json!({}))).is_ok() {
            std::thread::sleep(std::time::Duration::from_secs(8));
        }
        let after = api.apps()?;
        let kept = after["apps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|app| managed(app) && list.iter().any(|tile| tile.matches(app)))
            .all(|app| written.iter().any(|(_, path)| app["image-path"].as_str().is_some_and(|image| clean_path(Path::new(image)) == clean_path(path))));
        if !kept {
            note = "Vibepollo synced this game from Steam and its sync put its own cover back, so the pick only changed Steam.".into();
        }
    }
    Ok(note)
}

pub fn force_sync() -> Result<()> {
    Api::stored()?.request("POST", "/api/steam/force_sync", Some(&json!({}))).map(|_| ())
}

pub fn connection() -> Result<usize> {
    Ok(Api::stored()?.apps()?["apps"].as_array().map_or(0, Vec::len))
}

pub fn current_apps() -> Result<Value> {
    if crate::credentials::load().is_some()
        && let Ok(apps) = Api::stored().and_then(|mut api| api.apps())
    {
        return Ok(apps);
    }
    read_apps(Path::new(APPS))
}

pub fn current_apps_with(service: &dyn crate::system::Vibepollo, file: &Path) -> Result<Value> {
    if service.signed_in()
        && let Ok(apps) = service.connect().and_then(|mut api| apps(api.as_mut()))
    {
        return Ok(apps);
    }
    read_apps(file)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    fn steam_game(name: &str, id: u32) -> Game {
        Game { app_id: Some(id), ..Game::review(name.into(), String::new()) }
    }

    fn local_game(name: &str, target: &str) -> Game {
        let target = PathBuf::from(target);
        Game { folder: target.parent().unwrap().to_owned(), target, ..Game::review(name.into(), String::new()) }
    }

    fn steam_tile(name: &str, id: u32) -> Tile {
        Tile { name: name.into(), launch: Launch::Steam(id), cwd: PathBuf::new(), art: Vec::new() }
    }

    fn apps() -> Value {
        json!({"apps": [
            {"name": "Desktop", "uuid": "A"},
            {"name": "Arma Reforger", "cmd": "cmd /c start \"\" steam://rungameid/1874880", "steam-id": "1874880", "steam-managed": "auto", "uuid": "B"},
            {"name": "Ready or Not (mine)", "cmd": "cmd /c start \"\" steam://rungameid/1144200", "uuid": "C"},
            {"name": "Renamed tile", "cmd": "\"D:\\Games\\Some Game\\Game.exe\"", "uuid": "D"},
            {"name": "Old Name", "cmd": "\"E:\\Other\\Old.exe\"", "uuid": "E"},
            {"name": "Ready or Not", "cmd": "cmd /c start \"\" steam://rungameid/1144200", "uuid": "F"}
        ]})
    }

    #[test]
    fn status_matches_steam_games_by_app_id_and_local_games_by_path_or_name() {
        let root = Path::new(r"D:\Games");
        let apps = apps();
        assert_eq!(status(&apps, &steam_game("Arma Reforger", 1_874_880), root), Some(SYNCED));
        assert_eq!(status(&apps, &steam_game("Ready or Not", 1_144_200), root), Some(ADDED));
        assert_eq!(status(&apps, &steam_game("Bodycam", 2_406_770), root), None);
        assert_eq!(status(&apps, &steam_game("Prefix", 187), root), None);
        assert_eq!(status(&apps, &local_game("Other", r"D:\Games\Some Game\game.EXE"), root), Some(ADDED));
        assert_eq!(status(&apps, &local_game("Old Name", r"D:\Games\Old\Old.exe"), root), Some(ADDED));
        assert_eq!(status(&apps, &local_game("New", r"D:\Games\New\New.exe"), root), None);
    }

    #[test]
    fn plan_updates_in_place_removes_duplicates_and_never_touches_synced_apps() {
        let list = apps()["apps"].as_array().unwrap().clone();
        let tiles = [steam_tile("Ready or Not", 1_144_200), steam_tile("Arma Reforger", 1_874_880)];
        let entries = [tiles[0].entry("cover.png".into()), tiles[1].entry("cover.png".into())];
        let steps = plan(&list, &tiles, &entries);
        let Step::Save(saved) = &steps[0] else { panic!("expected save") };
        assert_eq!((saved["index"].clone(), saved["uuid"].clone()), (json!(2), json!("C")));
        assert_eq!(saved["cmd"], "cmd /c start \"\" steam://rungameid/1144200");
        assert_eq!(steps[1], Step::Delete("F".into()));
        let Step::Save(fresh) = &steps[2] else { panic!("expected save") };
        assert_eq!(fresh["index"], json!(-1));
        assert_eq!(steps.len(), 3);
        assert_eq!(plan(&list, &tiles[..1], &[]), [Step::Delete("C".into()), Step::Delete("F".into())]);
    }

    #[test]
    fn executable_entries_follow_the_local_convention() {
        let tile = Tile { name: "Game".into(), launch: Launch::Executable(PathBuf::from(r"D:\Games\Game\game.exe")), cwd: PathBuf::from(r"D:\Games\Game"), art: Vec::new() };
        let entry = tile.entry(String::new());
        assert_eq!(entry["cmd"], "\"D:\\Games\\Game\\game.exe\"");
        assert_eq!((entry["wait-all"].clone(), entry["virtual-display"].clone()), (json!(true), json!(true)));
    }

    fn serve(requests: usize) -> (String, Arc<Mutex<Vec<String>>>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let base = format!("http://127.0.0.1:{}", listener.local_addr().unwrap().port());
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().take(requests) {
                let mut stream = stream.unwrap();
                let mut reader = BufReader::new(stream.try_clone().unwrap());
                let mut head = String::new();
                let mut length = 0;
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                        length = value.trim().parse().unwrap();
                    }
                    if line == "\r\n" {
                        break;
                    }
                    head.push_str(&line);
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let first = head.lines().next().unwrap().to_owned();
                let authed = head.contains("session=s1") && head.to_ascii_lowercase().contains("x-csrf-token: t");
                log.lock().unwrap().push(format!("{first} {}", String::from_utf8_lossy(&body)));
                let (cookie, reply) = if first.starts_with("GET /api/csrf-token") {
                    ("", r#"{"csrf_token":"t"}"#.to_owned())
                } else if first.starts_with("POST /api/auth/login") {
                    ("Set-Cookie: session=s1; HttpOnly\r\n", r#"{"status":true}"#.to_owned())
                } else if !authed {
                    ("", r#"{"status":false,"error":"Unauthorized"}"#.to_owned())
                } else if first.starts_with("GET /api/apps") {
                    ("", apps().to_string())
                } else {
                    ("", r#"{"status":true}"#.to_owned())
                };
                let code = if !authed && !first.contains("csrf") && !first.contains("login") { "401 Unauthorized" } else { "200 OK" };
                write!(stream, "HTTP/1.1 {code}\r\n{cookie}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).unwrap();
            }
        });
        (base, seen)
    }

    #[test]
    fn api_signs_in_and_sends_session_and_csrf_headers() {
        let (base, seen) = serve(6);
        let mut api = Api::sign_in(&base, "user", "secret").unwrap();
        assert_eq!(api.apps().unwrap()["apps"].as_array().unwrap().len(), 6);
        apply(&mut api, &Step::Save(json!({"name": "New", "index": -1}))).unwrap();
        apply(&mut api, &Step::Delete("C".into())).unwrap();
        let seen = seen.lock().unwrap();
        assert!(seen[1].starts_with("POST /api/auth/login") && seen[1].contains("\"username\":\"user\""));
        assert!(seen[4].starts_with("POST /api/apps ") && seen[4].contains("\"index\":-1"));
        assert!(seen[5].starts_with("DELETE /api/apps/C "));
    }

    #[test]
    fn api_reports_missing_sign_in_and_refuses_remote_hosts() {
        let (base, _) = serve(3);
        let mut api = Api { http: reqwest::blocking::Client::new(), base, cookies: String::new(), csrf: String::new() };
        api.refresh_csrf().unwrap();
        assert_eq!(api.apps().unwrap_err(), SIGN_IN);
        assert!(Api::sign_in("https://example.com", "user", "secret").is_err());
        assert!(apply(&mut api, &Step::Delete("../config".into())).is_err());
    }
}

#[cfg(test)]
mod cover_tests {
    use super::*;
    use image::{DynamicImage, Rgba, RgbaImage};

    fn write(path: &Path, image: RgbaImage, format: image::ImageFormat) {
        DynamicImage::ImageRgba8(image).save_with_format(path, format).unwrap();
    }

    #[test]
    fn synced_entries_with_placeholder_or_missing_covers_are_reported() {
        let dir = tempfile::tempdir().unwrap();
        let grey = dir.path().join("steam_2807960.png");
        write(&grey, RgbaImage::from_pixel(600, 900, Rgba([75, 75, 75, 255])), image::ImageFormat::Png);
        let good = dir.path().join("good.png");
        write(&good, RgbaImage::from_fn(600, 900, |x, y| Rgba([(x % 256) as u8, (y % 256) as u8, ((x * y) % 256) as u8, 255])), image::ImageFormat::Png);
        let apps = json!({"apps": [
            {"name": "Battlefield 6", "steam-id": "2807960", "steam-managed": "auto", "image-path": grey.to_string_lossy()},
            {"name": "Missing", "steam-id": "1", "steam-managed": "auto", "image-path": dir.path().join("nope.png").to_string_lossy()},
            {"name": "Default", "steam-id": "2", "steam-managed": "auto", "image-path": "./assets/steam.png"},
            {"name": "Fine", "steam-id": "3", "steam-managed": "auto", "image-path": good.to_string_lossy()},
            {"name": "Mine", "image-path": grey.to_string_lossy()}
        ]});
        let ids: Vec<u32> = cover_problems(&apps).into_iter().map(|(id, _)| id).collect();
        assert_eq!(ids, [2_807_960, 1, 2]);
    }

    #[test]
    fn fixed_entry_keeps_sync_fields_and_position() {
        let app = json!({"name": "Battlefield 6", "steam-id": "2807960", "steam-managed": "auto", "uuid": "U", "image-path": "old.png", "steam-artwork-path": "a.jpg"});
        let entry = fixed_entry(&app, 4, Path::new(r"D:\Games\_covers\steam_2807960.png"));
        assert_eq!(entry["image-path"], "D:/Games/_covers/steam_2807960.png");
        assert_eq!((entry["index"].clone(), entry["uuid"].clone(), entry["steam-managed"].clone()), (json!(4), json!("U"), json!("auto")));
        assert_eq!(entry["steam-artwork-path"], "a.jpg");
    }
}
