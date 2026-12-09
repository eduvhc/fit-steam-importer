use fit::catalog::dropped;
use std::fs;

#[test]
fn a_folder_or_exe_inside_the_games_folder_resolves_to_its_game_folder() {
    let root = tempfile::tempdir().unwrap();
    let game = root.path().join("Hades");
    fs::create_dir_all(game.join("x64")).unwrap();
    fs::write(game.join("x64").join("Hades.exe"), b"MZ").unwrap();
    let folder = dropped(root.path(), &game);
    assert_eq!((folder.kind, folder.inside, folder.exe), ("dir", true, None));
    assert_eq!(folder.folder, game.to_string_lossy());
    let exe = dropped(root.path(), &game.join("x64").join("Hades.exe"));
    assert_eq!((exe.kind, exe.inside), ("exe", true));
    assert_eq!(exe.folder, game.to_string_lossy());
    assert!(exe.exe.unwrap().ends_with("Hades.exe"));
}

#[test]
fn paths_outside_the_games_folder_are_flagged() {
    let root = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    fs::write(other.path().join("game.exe"), b"MZ").unwrap();
    let outside = dropped(root.path(), &other.path().join("game.exe"));
    assert_eq!((outside.kind, outside.inside), ("exe", false));
    assert_eq!(outside.folder, other.path().to_string_lossy());
    assert!(!dropped(root.path(), root.path()).inside, "the games folder itself is not a game");
    let sibling = root.path().to_string_lossy().into_owned() + "-other";
    assert!(!dropped(root.path(), std::path::Path::new(&sibling)).inside, "a folder that only shares the prefix is outside");
}

#[test]
fn other_files_and_missing_paths_are_named() {
    let root = tempfile::tempdir().unwrap();
    fs::write(root.path().join("notes.txt"), b"hi").unwrap();
    assert_eq!(dropped(root.path(), &root.path().join("notes.txt")).kind, "other");
    assert_eq!(dropped(root.path(), &root.path().join("Nope")).kind, "missing");
}
