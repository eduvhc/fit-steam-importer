use fit::{Game, Result, system::Request, undo};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

fn shortcut(id: u32) -> Game {
    let target = PathBuf::from("D:/Games/Hades/Hades.exe");
    Game { shortcut_id: Some(id), folder: target.parent().unwrap().to_owned(), target, ..Game::review("Hades".into(), String::new()) }
}

#[test]
fn a_removed_shortcut_and_its_artwork_come_back_byte_for_byte() {
    let dir = tempfile::tempdir().unwrap();
    let config = dir.path().join("config");
    fs::create_dir_all(config.join("grid")).unwrap();
    let vdf = config.join("shortcuts.vdf");
    fs::write(&vdf, b"before-bytes").unwrap();
    fs::write(config.join("grid/77p.png"), b"capsule").unwrap();
    fs::write(config.join("grid/77_hero.jpg"), b"hero").unwrap();
    fs::write(config.join("grid/88p.png"), b"other game").unwrap();
    let mut files = undo::capture_steam(&vdf, &[shortcut(77)]).unwrap();
    assert_eq!(files.art.len(), 2);
    fs::write(&vdf, b"after-bytes").unwrap();
    fs::remove_file(config.join("grid/77p.png")).unwrap();
    fs::remove_file(config.join("grid/77_hero.jpg")).unwrap();
    files.after = Some(fs::read(&vdf).unwrap());
    undo::restore_steam(&files).unwrap();
    assert_eq!(fs::read(&vdf).unwrap(), b"before-bytes");
    assert_eq!(fs::read(config.join("grid/77p.png")).unwrap(), b"capsule");
    assert_eq!(fs::read(config.join("grid/77_hero.jpg")).unwrap(), b"hero");
    assert_eq!(fs::read(config.join("grid/88p.png")).unwrap(), b"other game");
}

#[test]
fn nothing_is_put_back_when_steam_changed_in_between() {
    let dir = tempfile::tempdir().unwrap();
    let vdf = dir.path().join("shortcuts.vdf");
    fs::write(&vdf, b"before").unwrap();
    let mut files = undo::capture_steam(&vdf, &[shortcut(1)]).unwrap();
    files.after = Some(b"after".to_vec());
    fs::write(&vdf, b"someone else changed it").unwrap();
    assert!(undo::restore_steam(&files).is_err());
    assert_eq!(fs::read(&vdf).unwrap(), b"someone else changed it");
}

struct Recorder {
    apps: Vec<Value>,
    posts: Vec<Value>,
}

impl Request for Recorder {
    fn request(&mut self, method: &str, path: &str, body: Option<&Value>) -> Result<Value> {
        match (method, path) {
            ("GET", "/api/apps") => Ok(json!({ "apps": self.apps })),
            ("POST", "/api/apps") => {
                self.posts.push(body.cloned().unwrap());
                Ok(json!({ "status": true }))
            }
            _ => Err(format!("unexpected {method} {path}").into()),
        }
    }
}

#[test]
fn removed_vibepollo_apps_are_saved_again_with_their_own_settings() {
    let removed = json!({ "uuid": "A-1", "name": "Hades", "cmd": "D:/Games/Hades/Hades.exe", "image-path": "D:/Games/_covers/hades.png", "exclude-global-prep-cmd": true });
    let still_there = json!({ "uuid": "B-2", "name": "Portal" });
    let mut api = Recorder { apps: vec![still_there.clone()], posts: Vec::new() };
    assert_eq!(undo::restore_apps(&mut api, &[removed.clone(), still_there]).unwrap(), 1);
    assert_eq!(api.posts.len(), 1);
    let mut expected = removed;
    expected["index"] = json!(-1);
    assert_eq!(api.posts[0], expected);
}
