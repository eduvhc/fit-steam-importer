use crate::{
    Result,
    artwork::{Candidate, Kind},
};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::Arc;

pub const BASE: &str = "https://www.steamgriddb.com/api/v2";
pub const STYLES: &[&str] = &["alternate", "blurred", "white_logo", "material", "no_logo", "official", "white", "black", "custom"];
pub const NO_KEY: &str = "Add a SteamGridDB API key in Settings → Integrations to browse community artwork.";

#[derive(Clone, Debug, Default, Deserialize, Serialize, PartialEq, specta::Type)]
#[serde(default, rename_all = "camelCase")]
pub struct Filters {
    pub styles: Vec<String>,
    pub dimensions: Vec<String>,
    pub animation: String,
    pub nsfw: bool,
    pub humor: bool,
    pub epilepsy: bool,
    pub page: u32,
}

impl Filters {
    pub fn from_settings() -> Self {
        let settings = crate::settings::current();
        Self {
            styles: settings.sgdb_styles.split(',').filter(|style| !style.is_empty()).map(str::to_owned).collect(),
            dimensions: Vec::new(),
            animation: if settings.sgdb_static_only { "static" } else { "any" }.into(),
            nsfw: settings.sgdb_nsfw,
            humor: settings.sgdb_humor,
            epilepsy: settings.sgdb_epilepsy,
            page: 0,
        }
    }
}

pub fn endpoint(kind: Kind) -> &'static str {
    match kind {
        Kind::Capsule | Kind::Wide => "grids",
        Kind::Hero => "heroes",
        Kind::Logo => "logos",
        Kind::Icon => "icons",
    }
}

fn kind_styles(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Capsule | Kind::Wide => &["alternate", "blurred", "white_logo", "material", "no_logo"],
        Kind::Hero => &["alternate", "blurred", "material"],
        Kind::Logo => &["official", "white", "black", "custom"],
        Kind::Icon => &["official", "custom"],
    }
}

fn kind_dimensions(kind: Kind) -> &'static [&'static str] {
    match kind {
        Kind::Capsule => &["600x900", "342x482", "660x930"],
        Kind::Wide => &["460x215", "920x430"],
        Kind::Hero => &["1920x620", "3840x1240", "1600x650"],
        Kind::Logo | Kind::Icon => &[],
    }
}

pub fn query(kind: Kind, filters: &Filters) -> Vec<(&'static str, String)> {
    let mut query = Vec::new();
    let styles: Vec<&str> = filters.styles.iter().map(String::as_str).filter(|style| kind_styles(kind).contains(style)).collect();
    if !styles.is_empty() {
        query.push(("styles", styles.join(",")));
    }
    let allowed = kind_dimensions(kind);
    let dimensions: Vec<&str> = filters.dimensions.iter().map(String::as_str).filter(|size| allowed.contains(size)).collect();
    let dimensions = if dimensions.is_empty() { allowed.to_vec() } else { dimensions };
    if !dimensions.is_empty() {
        query.push(("dimensions", dimensions.join(",")));
    }
    query.push(("mimes", if kind == Kind::Logo || kind == Kind::Icon { "image/png" } else { "image/png,image/jpeg" }.into()));
    query.push((
        "types",
        match filters.animation.as_str() {
            "animated" => "animated",
            "any" => "static,animated",
            _ => "static",
        }
        .into(),
    ));
    for (name, on) in [("nsfw", filters.nsfw), ("humor", filters.humor), ("epilepsy", filters.epilepsy)] {
        query.push((name, if on { "any" } else { "false" }.into()));
    }
    query.push(("page", filters.page.to_string()));
    query
}

pub struct Sgdb {
    web: Arc<dyn crate::system::Web>,
    base: String,
    key: String,
}

impl Sgdb {
    pub fn new(base: &str, key: &str) -> Result<Self> {
        Self::with(Arc::new(crate::system::HttpWeb::new()?), base, key)
    }

    pub fn with(web: Arc<dyn crate::system::Web>, base: &str, key: &str) -> Result<Self> {
        let key = key.trim();
        if key.is_empty() || !key.bytes().all(|c| c.is_ascii_alphanumeric()) {
            return Err("The SteamGridDB API key should be the 32 letters and digits shown on your SteamGridDB preferences page.".into());
        }
        Ok(Self { web, base: base.trim_end_matches('/').into(), key: key.into() })
    }

    pub fn stored() -> Result<Self> {
        let (_, key) = crate::credentials::load_from(crate::credentials::SGDB).ok_or(NO_KEY)?;
        Self::new(BASE, &key)
    }

    fn get(&self, path: &str, query: &[(&str, String)]) -> Result<Value> {
        let response =
            self.web.get(&format!("{}{path}", self.base), query, &[("Authorization", format!("Bearer {}", self.key))]).map_err(|error| format!("SteamGridDB could not be reached: {error}"))?;
        let status = response.status;
        if status == 401 {
            return Err("SteamGridDB rejected the API key.".into());
        }
        let body: Value = serde_json::from_slice(&response.body).unwrap_or(Value::Null);
        if status == 404 {
            return Err("SteamGridDB has no entry for this game.".into());
        }
        if !(200..300).contains(&status) || body["success"] != true {
            let errors = body["errors"].as_array().map_or_default(|list| list.iter().filter_map(Value::as_str).collect::<Vec<_>>().join(" "));
            return Err(format!("SteamGridDB answered {status}. {errors}").trim().to_owned().into());
        }
        Ok(body["data"].clone())
    }

    pub fn test(&self) -> Result<()> {
        self.get("/search/autocomplete/portal", &[]).map(|_| ())
    }

    pub fn search(&self, term: &str) -> Result<Vec<(u64, String)>> {
        let term = term.trim();
        if term.is_empty() {
            return Ok(Vec::new());
        }
        let encoded: String = term.bytes().map(|byte| if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) { (byte as char).to_string() } else { format!("%{byte:02X}") }).collect();
        Ok(self.get(&format!("/search/autocomplete/{encoded}"), &[])?.as_array().into_iter().flatten().filter_map(|game| Some((game["id"].as_u64()?, game["name"].as_str()?.to_owned()))).collect())
    }

    pub fn game(&self, steam_id: Option<u32>, name: &str) -> Result<(u64, String)> {
        if let Some(id) = steam_id
            && let Ok(game) = self.get(&format!("/games/steam/{id}"), &[])
            && let Some(found) = game["id"].as_u64()
        {
            return Ok((found, game["name"].as_str().unwrap_or(name).to_owned()));
        }
        self.search(name)?.into_iter().next().ok_or_else(|| format!("SteamGridDB found nothing for {name}.").into())
    }

    pub fn assets(&self, game: u64, kind: Kind, filters: &Filters) -> Result<Vec<Candidate>> {
        let data = self.get(&format!("/{}/game/{game}", endpoint(kind)), &query(kind, filters))?;
        Ok(data
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|item| {
                let url = item["url"].as_str()?.to_owned();
                if !crate::artwork::allowed_url(&url) {
                    return None;
                }
                let mime = item["mime"].as_str().unwrap_or_default();
                let width = item["width"].as_u64().unwrap_or(0) as u32;
                let height = item["height"].as_u64().unwrap_or(0) as u32;
                Some(Candidate {
                    source: "steamgriddb".into(),
                    thumb: item["thumb"].as_str().filter(|thumb| crate::artwork::allowed_url(thumb)).unwrap_or(&url).to_owned(),
                    label: format!("{width}×{height}"),
                    style: item["style"].as_str().unwrap_or_default().to_owned(),
                    animated: filters.animation == "animated"
                        || matches!(mime, "image/webp" | "image/gif")
                        || item["thumb"].as_str().is_some_and(|thumb| std::path::Path::new(thumb).extension().is_some_and(|ext| ext.eq_ignore_ascii_case("webm"))),
                    author: item["author"]["name"].as_str().unwrap_or_default().to_owned(),
                    url,
                    width,
                    height,
                })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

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
                loop {
                    let mut line = String::new();
                    reader.read_line(&mut line).unwrap();
                    if line == "\r\n" || line.is_empty() {
                        break;
                    }
                    head.push_str(&line);
                }
                let first = head.lines().next().unwrap().to_owned();
                log.lock().unwrap().push(first.clone());
                let authed = head.to_ascii_lowercase().contains("authorization: bearer abc123");
                let (code, reply) = if !authed {
                    ("401 Unauthorized", r#"{"success":false,"errors":["Unauthorized"]}"#.to_owned())
                } else if first.starts_with("GET /games/steam/400 ") {
                    ("200 OK", r#"{"success":true,"data":{"id":7,"name":"Portal"}}"#.to_owned())
                } else if first.starts_with("GET /games/steam/") {
                    ("404 Not Found", r#"{"success":false,"errors":["Game not found"]}"#.to_owned())
                } else if first.starts_with("GET /search/autocomplete/") {
                    ("200 OK", r#"{"success":true,"data":[{"id":9,"name":"Fit Game"},{"id":10,"name":"Fit Game 2"}]}"#.to_owned())
                } else if first.starts_with("GET /grids/game/7?") {
                    ("200 OK", r#"{"success":true,"data":[{"id":1,"url":"https://cdn2.steamgriddb.com/grid/a.png","thumb":"https://cdn2.steamgriddb.com/thumb/a.png","width":600,"height":900,"style":"alternate","mime":"image/png","author":{"name":"artist"}},{"id":2,"url":"https://evil.example/x.png","thumb":"https://evil.example/x.png","width":600,"height":900}]}"#.to_owned())
                } else {
                    ("200 OK", r#"{"success":true,"data":[]}"#.to_owned())
                };
                write!(stream, "HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).unwrap();
            }
        });
        (base, seen)
    }

    #[test]
    fn looks_up_by_steam_id_then_by_name_and_keeps_only_trusted_images() {
        let (base, seen) = serve(6);
        let client = Sgdb::new(&base, "abc123").unwrap();
        assert_eq!(client.game(Some(400), "Portal").unwrap(), (7, "Portal".into()));
        assert_eq!(client.game(Some(1), "Fit Game").unwrap().0, 9);
        assert_eq!(client.game(None, "Fit Game").unwrap().0, 9);
        let found = client.assets(7, Kind::Capsule, &Filters { styles: vec!["alternate".into(), "official".into()], animation: "static".into(), ..Filters::default() }).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].width, found[0].style.as_str(), found[0].author.as_str()), (600, "alternate", "artist"));
        let requests = seen.lock().unwrap().clone();
        let grid = requests.iter().find(|line| line.contains("/grids/")).unwrap();
        assert!(grid.contains("styles=alternate&") && !grid.contains("official"));
        assert!(grid.contains("dimensions=600x900%2C342x482%2C660x930") && grid.contains("types=static") && grid.contains("nsfw=false"));
        assert!(Sgdb::new(&base, "wrong").unwrap().test().unwrap_err().contains("rejected"));
    }

    #[test]
    fn filters_follow_the_asset_type() {
        let filters = Filters { styles: vec!["blurred".into(), "white".into()], dimensions: vec!["920x430".into(), "600x900".into()], animation: "any".into(), nsfw: true, ..Filters::default() };
        let wide = query(Kind::Wide, &filters);
        assert!(wide.contains(&("styles", "blurred".into())) && wide.contains(&("dimensions", "920x430".into())));
        assert!(wide.contains(&("types", "static,animated".into())) && wide.contains(&("nsfw", "any".into())) && wide.contains(&("humor", "false".into())));
        let logo = query(Kind::Logo, &filters);
        assert!(logo.contains(&("styles", "white".into())) && !logo.iter().any(|(name, _)| *name == "dimensions"));
        assert_eq!(endpoint(Kind::Hero), "heroes");
        assert!(Sgdb::new(BASE, "not a key!").is_err());
    }
}
