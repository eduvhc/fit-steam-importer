//! Signs in to a fake Steam Deck: an in-process SSH server (russh) on 127.0.0.1 that runs each command with
//! Git's bash in a temporary home folder. ssh.exe, the askpass helper and the Deck sync commands are the real ones;
//! no real Deck is involved. Skipped when ssh.exe or Git's bash is not installed.

use fit::deck_ssh::{Auth, Connection, trust_new_key, use_key};
use russh::server::{Auth as Answer, Msg, Server as _, Session, VerifiedPublicKey};
use russh::{Channel, ChannelId};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    process::ChildStdin,
    sync::Mutex,
};

const PASSWORD: &str = "correct horse battery staple";

fn bash() -> Option<PathBuf> {
    #[cfg(unix)]
    let candidates = [Some(PathBuf::from("/bin/bash"))];
    #[cfg(windows)]
    let candidates = [std::env::var_os("FIT_TEST_BASH").map(PathBuf::from), Some(r"C:\Program Files\Git\bin\bash.exe".into()), Some(r"C:\Program Files\Git\usr\bin\bash.exe".into())];
    candidates.into_iter().flatten().find(|path| path.exists())
}

fn tools() -> Option<PathBuf> {
    let ssh = std::process::Command::new(if cfg!(windows) { "ssh.exe" } else { "ssh" }).arg("-V").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|status| status.success());
    if !ssh {
        eprintln!("skipped: ssh.exe is not installed");
        return None;
    }
    let found = bash();
    if found.is_none() {
        eprintln!("skipped: Git's bash is not installed");
    }
    found
}

fn keygen(path: &Path) {
    let status =
        std::process::Command::new(if cfg!(windows) { "ssh-keygen.exe" } else { "ssh-keygen" }).args(["-q", "-t", "ed25519", "-N", ""]).arg("-f").arg(path).stdin(Stdio::null()).status().unwrap();
    assert!(status.success());
}

#[derive(Clone)]
struct Deck {
    home: PathBuf,
    bash: PathBuf,
    password: Option<String>,
    stdin: Arc<Mutex<HashMap<ChannelId, ChildStdin>>>,
}

impl russh::server::Server for Deck {
    type Handler = Self;
    fn new_client(&mut self, _: Option<std::net::SocketAddr>) -> Self {
        Deck { stdin: Arc::default(), ..self.clone() }
    }
}

impl russh::server::Handler for Deck {
    type Error = russh::Error;

    async fn auth_password(&mut self, _user: &str, password: &str) -> Result<Answer, Self::Error> {
        Ok(if self.password.as_deref() == Some(password) { Answer::Accept } else { Answer::reject() })
    }

    async fn auth_publickey(&mut self, _user: &str, key: VerifiedPublicKey<'_>) -> Result<Answer, Self::Error> {
        let offered = key.public_key.to_openssh().unwrap_or_default();
        let offered = offered.split_whitespace().nth(1).unwrap_or("x").to_owned();
        let allowed = std::fs::read_to_string(self.home.join(".ssh/authorized_keys")).unwrap_or_default();
        Ok(if allowed.lines().any(|line| line.split_whitespace().nth(1) == Some(offered.as_str())) { Answer::Accept } else { Answer::reject() })
    }

    async fn channel_open_session(&mut self, _channel: Channel<Msg>, reply: russh::server::ChannelOpenHandle, _session: &mut Session) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    async fn exec_request(&mut self, channel: ChannelId, data: &[u8], session: &mut Session) -> Result<(), Self::Error> {
        let script = String::from_utf8_lossy(data).into_owned();
        let mut child = tokio::process::Command::new(&self.bash)
            .arg("-c")
            .arg(&script)
            .env("HOME", &self.home)
            .current_dir(&self.home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("bash");
        self.stdin.lock().await.insert(channel, child.stdin.take().unwrap());
        session.channel_success(channel)?;
        let handle = session.handle();
        tokio::spawn(async move {
            let (mut out, mut err) = (Vec::new(), Vec::new());
            let mut stdout = child.stdout.take().unwrap();
            let mut stderr = child.stderr.take().unwrap();
            let _ = tokio::join!(stdout.read_to_end(&mut out), stderr.read_to_end(&mut err));
            let status = child.wait().await.map_or(1, |status| status.code().unwrap_or(1));
            if !out.is_empty() {
                let _ = handle.data(channel, out).await;
            }
            if !err.is_empty() {
                let _ = handle.extended_data(channel, 1, err).await;
            }
            let _ = handle.exit_status_request(channel, status as u32).await;
            let _ = handle.eof(channel).await;
            let _ = handle.close(channel).await;
        });
        Ok(())
    }

    async fn data(&mut self, channel: ChannelId, data: &[u8], _session: &mut Session) -> Result<(), Self::Error> {
        if let Some(stdin) = self.stdin.lock().await.get_mut(&channel) {
            let _ = stdin.write_all(data).await;
        }
        Ok(())
    }

    async fn channel_eof(&mut self, channel: ChannelId, _session: &mut Session) -> Result<(), Self::Error> {
        if let Some(mut stdin) = self.stdin.lock().await.remove(&channel) {
            let _ = stdin.shutdown().await;
        }
        Ok(())
    }
}

struct Fixture {
    _runtime: tokio::runtime::Runtime,
    port: u16,
    home: PathBuf,
    data: PathBuf,
    _dir: tempfile::TempDir,
}

fn start(password: Option<&str>) -> Option<Fixture> {
    let bash = tools()?;
    let dir = tempfile::tempdir().unwrap();
    let home = dir.path().join("home");
    let data = dir.path().join("app data");
    std::fs::create_dir_all(home.join(".ssh")).unwrap();
    std::fs::create_dir_all(&data).unwrap();
    keygen(&dir.path().join("host_key"));
    let key = russh::keys::load_secret_key(dir.path().join("host_key"), None).unwrap();
    let runtime = tokio::runtime::Builder::new_multi_thread().enable_all().build().unwrap();
    let config = Arc::new(russh::server::Config { keys: vec![key], auth_rejection_time: Duration::from_millis(10), auth_rejection_time_initial: Some(Duration::ZERO), ..Default::default() });
    let deck = Deck { home: home.clone(), bash, password: password.map(str::to_owned), stdin: Arc::default() };
    let port = runtime.block_on(async move {
        let socket = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = socket.local_addr().unwrap().port();
        tokio::spawn(async move {
            let mut deck = deck;
            let _ = deck.run_on_socket(config, &socket).await;
        });
        port
    });
    Some(Fixture { _runtime: runtime, port, home, data, _dir: dir })
}

fn connection(fixture: &Fixture, auth: Auth) -> Connection {
    let mut connection = Connection::new("deck", "127.0.0.1", auth, Some(&fixture.data)).unwrap();
    connection.port = fixture.port;
    connection.askpass = PathBuf::from(env!("CARGO_BIN_EXE_fit-steam-importer"));
    #[cfg(unix)]
    if let Auth::Password(target) = &connection.auth {
        use std::os::unix::fs::PermissionsExt;
        // A headless test runner has no login keyring. Use the fixture password only.
        connection.askpass = fixture.home.join("askpass");
        let answer = if target == "test-correct" { PASSWORD } else { "wrong" };
        std::fs::write(&connection.askpass, format!("#!/bin/sh\necho '{answer}'\n")).unwrap();
        std::fs::set_permissions(&connection.askpass, std::fs::Permissions::from_mode(0o700)).unwrap();
    }
    connection.connect_timeout = 5;
    connection.command_timeout = Duration::from_secs(60);
    connection
}

/// A Credential Manager entry for one test, removed again when the test ends.
struct Secret {
    name: String,
    #[cfg(windows)]
    _guard: std::sync::MutexGuard<'static, ()>,
}
impl Secret {
    #[cfg(unix)]
    fn new(password: &str) -> Self {
        Self { name: if password == PASSWORD { "test-correct" } else { "test-wrong" }.into() }
    }
    #[cfg(windows)]
    fn new(password: &str) -> Self {
        // Keep real Windows askpass processes using the login vault isolated from one another.
        static VAULT: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let guard = VAULT.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let name = format!("Fit Steam Importer/Test-{}-{}", std::process::id(), NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        fit::credentials::save_to(&name, "deck", password).expect("Credential Manager");
        Secret { name, _guard: guard }
    }
}
#[cfg(windows)]
impl Drop for Secret {
    fn drop(&mut self) {
        let _ = fit::credentials::delete_from(&self.name);
    }
}

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8_lossy(&bytes).trim().to_owned()
}

#[test]
fn password_sign_in_runs_commands_and_passes_stdin() {
    let Some(deck) = start(Some(PASSWORD)) else { return };
    let secret = Secret::new(PASSWORD);
    let ssh = connection(&deck, Auth::Password(secret.name.clone()));
    assert_eq!(text(ssh.run("echo hello from the deck", &[]).unwrap()), "hello from the deck");
    assert_eq!(text(ssh.run("cat > note.txt && cat note.txt", b"written through stdin").unwrap()), "written through stdin");
    assert_eq!(std::fs::read_to_string(deck.home.join("note.txt")).unwrap(), "written through stdin");
    // The host may be hashed by the system OpenSSH configuration.
    let found = std::process::Command::new(if cfg!(windows) { "ssh-keygen.exe" } else { "ssh-keygen" })
        .args(["-F", &format!("[127.0.0.1]:{}", deck.port), "-f"])
        .arg(deck.data.join(fit::deck_ssh::KNOWN_HOSTS))
        .output()
        .unwrap();
    assert!(found.status.success(), "the host key is trusted in Fit’s own file");
}

#[test]
fn a_wrong_password_is_reported_plainly() {
    let Some(deck) = start(Some(PASSWORD)) else { return };
    let secret = Secret::new("not the password");
    let error = connection(&deck, Auth::Password(secret.name.clone())).run("true", &[]).unwrap_err();
    assert!(error.contains("did not accept the password"), "{error}");
    let problem = fit::steps::friendly(&error);
    assert_eq!(problem.title, "Wrong Deck password");
}

#[test]
fn a_missing_password_does_not_hang() {
    let Some(deck) = start(Some(PASSWORD)) else { return };
    let started = std::time::Instant::now();
    let error = connection(&deck, Auth::Password("Fit Steam Importer/Test-never-saved".into())).run("true", &[]).unwrap_err();
    assert!(error.contains("did not accept the password"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(30));
}

#[test]
fn key_sign_in_with_an_installed_key() {
    let Some(deck) = start(None) else { return };
    let key = deck.data.join(fit::deck_ssh::KEY_FILE);
    let public = fit::deck_ssh::ensure_key(&key).unwrap();
    std::fs::write(deck.home.join(".ssh/authorized_keys"), format!("{public}\n")).unwrap();
    assert_eq!(text(connection(&deck, Auth::Key(key.clone())).run("echo key works", &[]).unwrap()), "key works");
    std::fs::write(deck.home.join(".ssh/authorized_keys"), "").unwrap();
    let error = connection(&deck, Auth::Key(key)).run("true", &[]).unwrap_err();
    assert!(error.contains("did not accept Fit's key"), "{error}");
}

#[test]
fn use_a_key_instead_installs_it_once_with_the_password_and_then_signs_in_with_it() {
    let Some(deck) = start(Some(PASSWORD)) else { return };
    let secret = Secret::new(PASSWORD);
    let password = connection(&deck, Auth::Password(secret.name.clone()));
    let key = deck.data.join(fit::deck_ssh::KEY_FILE);
    use_key(&password, &key).unwrap();
    use_key(&password, &key).unwrap();
    let authorized = std::fs::read_to_string(deck.home.join(".ssh/authorized_keys")).unwrap();
    assert_eq!(authorized.lines().filter(|line| line.contains("fit-steam-importer")).count(), 1, "installed once, even when run twice");
    assert!(key.exists() && key.with_extension("pub").exists());
    assert_eq!(text(connection(&deck, Auth::Key(key)).run("echo signed in with the key", &[]).unwrap()), "signed in with the key");
}

#[test]
fn a_changed_host_key_is_refused_until_trusted_again() {
    let Some(deck) = start(Some(PASSWORD)) else { return };
    let other = deck.data.join("other_host_key");
    keygen(&other);
    let public = std::fs::read_to_string(other.with_extension("pub")).unwrap();
    let mut parts = public.split_whitespace();
    let line = format!("[127.0.0.1]:{} {} {}\n", deck.port, parts.next().unwrap(), parts.next().unwrap());
    let known = deck.data.join(fit::deck_ssh::KNOWN_HOSTS);
    std::fs::write(&known, line).unwrap();
    let secret = Secret::new(PASSWORD);
    let ssh = connection(&deck, Auth::Password(secret.name.clone()));
    let error = ssh.run("true", &[]).unwrap_err();
    assert!(error.contains("host key changed"), "{error}");
    assert_eq!(fit::steps::friendly(&error).title, "The Deck's SSH host key changed");
    trust_new_key(&known, "127.0.0.1", deck.port).unwrap();
    assert_eq!(text(ssh.run("echo trusted again", &[]).unwrap()), "trusted again");
}

#[test]
fn an_address_that_does_not_answer_times_out() {
    if tools().is_none() {
        return;
    }
    let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = silent.local_addr().unwrap().port();
    let data = tempfile::tempdir().unwrap();
    let mut ssh = Connection::new("deck", "127.0.0.1", Auth::Agent, Some(data.path())).unwrap();
    ssh.port = port;
    ssh.connect_timeout = 2;
    let started = std::time::Instant::now();
    let error = ssh.run("true", &[]).unwrap_err();
    assert!(error.contains("not reachable") || error.contains("closed the connection"), "{error}");
    assert!(started.elapsed() < Duration::from_secs(30));
    drop(silent);
}

#[test]
fn a_closed_port_and_an_unknown_name_are_told_apart() {
    if tools().is_none() {
        return;
    }
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let data = tempfile::tempdir().unwrap();
    let mut refused = Connection::new("deck", "127.0.0.1", Auth::Agent, Some(data.path())).unwrap();
    refused.port = port;
    let error = refused.run("true", &[]).unwrap_err();
    assert!(error.contains("SSH is not turned on"), "{error}");
    assert_eq!(fit::steps::friendly(&error).title, "SSH is off on the Deck");
    let unknown = Connection::new("deck", "no-such-deck.invalid", Auth::Agent, Some(data.path())).unwrap();
    let error = unknown.run("true", &[]).unwrap_err();
    assert!(error.contains("could not find no-such-deck.invalid"), "{error}");
    assert_eq!(fit::steps::friendly(&error).title, "Deck not found");
}

fn keyed_files(deck: &Fixture) -> fit::deck::Ssh {
    let key = deck.data.join(fit::deck_ssh::KEY_FILE);
    let public = fit::deck_ssh::ensure_key(&key).unwrap();
    std::fs::write(deck.home.join(".ssh/authorized_keys"), format!("{public}\n")).unwrap();
    fit::deck::Ssh::with(connection(deck, Auth::Key(key)))
}

#[test]
fn deck_sync_commands_work_over_ssh_and_a_second_plan_is_empty() {
    let Some(deck) = start(None) else { return };
    let config_dir = deck.home.join(".local/share/Steam/userdata/4242/config");
    std::fs::create_dir_all(&config_dir).unwrap();
    std::fs::write(config_dir.join("localconfig.vdf"), "\"UserLocalConfigStore\" {}").unwrap();
    let moonlight = deck.home.join(fit::deck::MOONLIGHT_CONF);
    std::fs::create_dir_all(moonlight.parent().unwrap()).unwrap();
    std::fs::write(&moonlight, "[hosts]\n1\\hostname=GAMING-PC\n").unwrap();
    let files = keyed_files(&deck);
    let png = {
        let mut bytes = Vec::new();
        image::RgbImage::new(4, 6).write_to(&mut std::io::Cursor::new(&mut bytes), image::ImageFormat::Png).unwrap();
        bytes
    };
    let wanted = vec![fit::deck::Wanted { title: "Hades".into(), steam: false, art: vec![(fit::artwork::Kind::Capsule, png)] }];
    let config = fit::deck::Config { steam_collection: "PC · Steam".into(), local_collection: "PC · Non-Steam".into(), kind_collections: true, ..Default::default() };
    let report = fit::deck::sync(&files, &wanted, &config, 7).unwrap();
    assert_eq!((report.user.as_str(), report.host.as_str(), report.added), ("4242", "GAMING-PC", 1));
    let shortcuts = std::fs::read(config_dir.join("shortcuts.vdf")).unwrap();
    assert_eq!(fit::deck::parse_shortcuts(&shortcuts).unwrap().len(), 1);
    assert!(config_dir.join(format!("grid/{}p.png", fit::deck::appid("Hades"))).exists());
    assert!(!fit::deck::game_running(&files).unwrap());
    let plan = fit::deck::preview(&files, &wanted, &config).unwrap();
    assert_eq!((plan.added, plan.updated, plan.removed), (0, 0, 0));
}

// SteamOS uses GNU tar, find and sha256sum. The fixture runs those same tools on Linux and Git Bash.
#[cfg(not(target_os = "macos"))]
#[test]
fn sends_a_game_over_openssh_and_retries_only_the_changes() {
    use fit::deck_copy::{self, Deck as _, SshRemote};
    let Some(deck) = start(None) else { return };
    let files = keyed_files(&deck);
    let remote = SshRemote::new(&files);
    let source = tempfile::tempdir().unwrap();
    let game = "Hero's Journey";
    let name = "árvore do mar.pak";
    let target = deck.home.join(deck_copy::ROOT).join(game);
    std::fs::write(source.path().join(name), b"first").unwrap();
    std::fs::write(source.path().join("game.exe"), b"MZ").unwrap();
    let send = || {
        let listing = deck_copy::parse_listing(&remote.listing().unwrap()).remove(game).unwrap_or_default();
        deck_copy::send(&remote, source.path(), game, game, &listing, &mut |_, _| Ok(())).unwrap()
    };
    assert_eq!(send(), 7);
    assert_eq!(send(), 0);
    std::fs::write(source.path().join(name), b"replacement").unwrap();
    assert_eq!(send(), 11);
    assert_eq!(std::fs::read(target.join(name)).unwrap(), b"replacement");
    assert_eq!(std::fs::read(target.join("game.exe")).unwrap(), b"MZ");
    // Exercise the resumable wire protocol without a multi-gigabyte fixture.
    let item = deck_copy::Entry { size: 9, mtime: 1_700_000_000 };
    std::fs::write(target.join("level.pak.fit-part"), b"abcOLD").unwrap();
    remote
        .append(game, "level.pak", 3, item, &mut |out| {
            out.write_all(b"defghi")?;
            Ok(())
        })
        .unwrap();
    assert_eq!(std::fs::read(target.join("level.pak")).unwrap(), b"abcdefghi");
    assert!(!target.join("level.pak.fit-part").exists());
}
