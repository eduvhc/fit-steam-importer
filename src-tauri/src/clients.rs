use crate::{Result, system::Request, vibepollo::Api};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const INPUT_CONTROLLER: u64 = 256;
pub const INPUT_TOUCH: u64 = 512;
pub const INPUT_PEN: u64 = 1024;
pub const INPUT_MOUSE: u64 = 2048;
pub const INPUT_KEYBOARD: u64 = 4096;
pub const CLIPBOARD_SET: u64 = 65_536;
pub const CLIPBOARD_READ: u64 = 131_072;
pub const FILE_UPLOAD: u64 = 262_144;
pub const FILE_DOWNLOAD: u64 = 524_288;
pub const SERVER_COMMAND: u64 = 1_048_576;
pub const LIST: u64 = 16_777_216;
pub const VIEW: u64 = 33_554_432;
pub const LAUNCH: u64 = 67_108_864;
pub const ALL_INPUTS: u64 = INPUT_CONTROLLER | INPUT_TOUCH | INPUT_PEN | INPUT_MOUSE | INPUT_KEYBOARD;
pub const ALL_ACTIONS: u64 = LIST | VIEW | LAUNCH;
pub const ALL: u64 = ALL_INPUTS | CLIPBOARD_SET | CLIPBOARD_READ | FILE_UPLOAD | FILE_DOWNLOAD | SERVER_COMMAND | ALL_ACTIONS;
pub const GAME_STREAMING: u64 = ALL_ACTIONS | ALL_INPUTS;

#[derive(Serialize, Debug, PartialEq, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Client {
    pub uuid: String,
    pub name: String,
    pub connected: bool,
    pub last_seen: Option<u64>,
    pub perm: u64,
    pub display_mode: String,
    pub allow_client_commands: bool,
}

#[derive(Deserialize, Default, Debug, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct Change {
    pub uuid: String,
    pub name: Option<String>,
    pub perm: Option<u64>,
    pub display_mode: Option<String>,
    pub allow_client_commands: Option<bool>,
}

fn number(value: &Value) -> Option<u64> {
    value.as_u64().or_else(|| value.as_f64().filter(|n| *n >= 0.0).map(|n| n as u64)).or_else(|| value.as_str().and_then(|text| text.trim().parse().ok()))
}

fn last_seen(value: &Value) -> Option<u64> {
    number(value).filter(|seen| *seen > 0).map(|seen| if seen < 1_000_000_000_000 { seen * 1000 } else { seen })
}

fn certs(data: &Value) -> Result<&Vec<Value>> {
    data["named_certs"].as_array().ok_or_else(|| "Vibepollo returned an unexpected client list.".into())
}

pub fn parse(data: &Value) -> Result<Vec<Client>> {
    Ok(certs(data)?
        .iter()
        .filter_map(|cert| {
            let uuid = cert["uuid"].as_str().filter(|uuid| !uuid.is_empty())?.to_owned();
            Some(Client {
                uuid,
                name: cert["name"].as_str().unwrap_or_default().to_owned(),
                connected: cert["connected"].as_bool().unwrap_or(false),
                last_seen: last_seen(&cert["last_seen"]),
                perm: number(&cert["perm"]).unwrap_or(0),
                display_mode: cert["display_mode"].as_str().unwrap_or_default().to_owned(),
                allow_client_commands: cert["allow_client_commands"].as_bool().unwrap_or(true),
            })
        })
        .collect())
}

pub fn update_body(raw: &Value, change: &Change) -> Result<Value> {
    let mut body = raw.as_object().cloned().ok_or("Vibepollo returned an unexpected client.")?;
    for field in ["connected", "last_seen"] {
        body.remove(field);
    }
    body.insert("uuid".into(), json!(change.uuid));
    if let Some(name) = &change.name {
        let name = name.trim();
        if name.is_empty() {
            return Err("A client needs a name.".into());
        }
        body.insert("name".into(), json!(name));
    }
    if let Some(perm) = change.perm {
        body.insert("perm".into(), json!(perm & ALL));
    } else if let Some(perm) = body.get("perm").and_then(number) {
        body.insert("perm".into(), json!(perm & ALL));
    }
    if let Some(mode) = &change.display_mode {
        let mode = mode.trim();
        if !mode.is_empty() && !valid_mode(mode) {
            return Err("Display mode must look like 1920x1080x60.".into());
        }
        body.insert("display_mode".into(), json!(mode));
    }
    if let Some(allow) = change.allow_client_commands {
        body.insert("allow_client_commands".into(), json!(allow));
    }
    Ok(Value::Object(body))
}

fn valid_mode(mode: &str) -> bool {
    let parts: Vec<&str> = mode.split('x').collect();
    (2..=3).contains(&parts.len()) && parts.iter().all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit() || b == b'.'))
}

pub fn list_with(api: &mut dyn Request) -> Result<Vec<Client>> {
    parse(&api.request("GET", "/api/clients/list", None)?)
}

pub fn update_with(api: &mut dyn Request, change: &Change) -> Result<()> {
    let data = api.request("GET", "/api/clients/list", None)?;
    let raw = certs(&data)?.iter().find(|cert| cert["uuid"] == change.uuid.as_str()).ok_or("That client is no longer paired.")?;
    let body = update_body(raw, change)?;
    api.request("POST", "/api/clients/update", Some(&body)).map(|_| ())
}

pub fn unpair_with(api: &mut dyn Request, uuid: &str) -> Result<()> {
    if uuid.is_empty() {
        return Err("That client is no longer paired.".into());
    }
    api.request("POST", "/api/clients/unpair", Some(&json!({"uuid": uuid}))).map(|_| ())
}

pub fn preset(name: &str) -> Result<u64> {
    match name {
        "streaming" => Ok(GAME_STREAMING),
        "full" => Ok(ALL),
        _ => Err(format!("Unknown permission preset {name}.").into()),
    }
}

pub fn list() -> Result<Vec<Client>> {
    list_with(&mut Api::stored()?)
}
pub fn update(change: &Change) -> Result<()> {
    update_with(&mut Api::stored()?, change)
}
pub fn unpair(uuid: &str) -> Result<()> {
    unpair_with(&mut Api::stored()?, uuid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{BufRead, BufReader, Read, Write},
        net::TcpListener,
        sync::{Arc, Mutex},
    };

    fn listing() -> Value {
        json!({"status": true, "platform": "windows", "named_certs": [
            {"uuid": "U1", "name": "TV Sony Bravia", "connected": true, "last_seen": 1_765_000_000, "perm": 67_116_800, "display_mode": "", "allow_client_commands": true, "do": [{"cmd": "x", "elevated": false}], "hdr_profile": "p", "future_field": {"keep": 1}},
            {"uuid": "U2", "name": "Steam Deck OLED", "connected": false, "last_seen": "1765000000123", "perm": "119480064", "display_mode": "1280x800x90", "allow_client_commands": false},
            {"name": "no uuid"}
        ]})
    }

    #[test]
    fn permission_bits_match_vibepollo_web_ui() {
        assert_eq!(ALL_INPUTS, 7936);
        assert_eq!(ALL_ACTIONS, 117_440_512);
        assert_eq!(ALL, 119_480_064);
        assert_eq!(CLIPBOARD_SET | CLIPBOARD_READ | FILE_UPLOAD | FILE_DOWNLOAD | SERVER_COMMAND, 2_031_616);
        assert_eq!(GAME_STREAMING & (CLIPBOARD_SET | CLIPBOARD_READ | SERVER_COMMAND | FILE_UPLOAD | FILE_DOWNLOAD), 0);
        assert_eq!(GAME_STREAMING & (LAUNCH | ALL_INPUTS), LAUNCH | ALL_INPUTS);
    }

    #[test]
    fn parse_reads_clients_and_normalises_last_seen() {
        let clients = parse(&listing()).unwrap();
        assert_eq!(clients.len(), 2);
        assert_eq!(clients[0].last_seen, Some(1_765_000_000_000));
        assert!(clients[0].connected && clients[0].allow_client_commands);
        assert_eq!((clients[1].perm, clients[1].last_seen, clients[1].display_mode.as_str()), (ALL, Some(1_765_000_000_123), "1280x800x90"));
        assert!(parse(&json!({"status": true})).is_err());
    }

    #[test]
    fn update_keeps_unknown_fields_and_drops_read_only_ones() {
        let raw = &listing()["named_certs"][0];
        let change = Change { uuid: "U1".into(), perm: Some(ALL | 1), name: Some("  Living room  ".into()), ..Change::default() };
        let body = update_body(raw, &change).unwrap();
        assert_eq!(body["future_field"], json!({"keep": 1}));
        assert_eq!(body["do"], raw["do"]);
        assert_eq!(body["hdr_profile"], "p");
        assert_eq!((body["perm"].clone(), body["name"].clone()), (json!(ALL), json!("Living room")));
        assert!(body.get("connected").is_none() && body.get("last_seen").is_none());
        assert_eq!(body["display_mode"], "");
    }

    #[test]
    fn update_validates_name_and_display_mode() {
        let raw = &listing()["named_certs"][1];
        assert!(update_body(raw, &Change { uuid: "U2".into(), name: Some(" ".into()), ..Change::default() }).is_err());
        assert!(update_body(raw, &Change { uuid: "U2".into(), display_mode: Some("big".into()), ..Change::default() }).is_err());
        let body = update_body(raw, &Change { uuid: "U2".into(), display_mode: Some("1920x1080x60".into()), allow_client_commands: Some(true), ..Change::default() }).unwrap();
        assert_eq!((body["display_mode"].clone(), body["allow_client_commands"].clone(), body["perm"].clone()), (json!("1920x1080x60"), json!(true), json!(ALL)));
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
                log.lock().unwrap().push(format!("{first} {}", String::from_utf8_lossy(&body)));
                let (cookie, reply) = if first.starts_with("GET /api/csrf-token") {
                    ("", r#"{"csrf_token":"t"}"#.to_owned())
                } else if first.starts_with("POST /api/auth/login") {
                    ("Set-Cookie: session=s1\r\n", r#"{"status":true}"#.to_owned())
                } else if first.starts_with("GET /api/clients/list") {
                    ("", listing().to_string())
                } else {
                    ("", r#"{"status":true}"#.to_owned())
                };
                write!(stream, "HTTP/1.1 200 OK\r\n{cookie}Content-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{reply}", reply.len()).unwrap();
            }
        });
        (base, seen)
    }

    #[test]
    fn api_lists_updates_and_unpairs_clients() {
        let (base, seen) = serve(8);
        let mut api = Api::sign_in(&base, "user", "secret").unwrap();
        assert_eq!(list_with(&mut api).unwrap().len(), 2);
        update_with(&mut api, &Change { uuid: "U2".into(), perm: Some(GAME_STREAMING), ..Change::default() }).unwrap();
        unpair_with(&mut api, "U1").unwrap();
        assert!(update_with(&mut api, &Change { uuid: "missing".into(), ..Change::default() }).is_err());
        let seen = seen.lock().unwrap();
        let update = seen.iter().find(|line| line.starts_with("POST /api/clients/update")).unwrap();
        assert!(update.contains(&format!("\"perm\":{GAME_STREAMING}")) && update.contains("\"display_mode\":\"1280x800x90\"") && !update.contains("last_seen"));
        assert!(seen.iter().any(|line| line.starts_with("POST /api/clients/unpair ") && line.contains("\"uuid\":\"U1\"")));
    }
}
