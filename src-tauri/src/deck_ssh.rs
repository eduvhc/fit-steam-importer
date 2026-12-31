//! How Fit signs in to the Steam Deck over OpenSSH (ssh.exe).
//!
//! Three ways to sign in:
//! - `agent`: a key from the SSH agent (for example Bitwarden or the OpenSSH agent), as before.
//! - `password`: the Deck user's password, kept only in Windows Credential Manager. ssh.exe asks Fit for it
//!   through SSH_ASKPASS: Fit starts itself with FIT_ASKPASS set, reads the password and prints it to ssh only.
//! - `key`: Fit's own ed25519 key in the app data folder, installed on the Deck once with the password.
//!
//! Host keys are trusted on first use and kept in Fit's own known_hosts file, so a changed key is reported
//! clearly and can be trusted again from the setup sheet.

use crate::{Result, Text};
use std::{
    io::Write,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

pub const CREDENTIAL: &str = "Fit Steam Importer/Deck";
pub const KEY_FILE: &str = "deck_ed25519";
pub const KNOWN_HOSTS: &str = "deck_known_hosts";
pub const ASKPASS_ENV: &str = "FIT_ASKPASS";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Auth {
    Agent,
    Key(PathBuf),
    /// The Credential Manager entry that holds the password.
    Password(String),
}

impl Auth {
    pub fn name(&self) -> &'static str {
        match self {
            Auth::Agent => "agent",
            Auth::Key(_) => "key",
            Auth::Password(_) => "password",
        }
    }
}

#[derive(Clone, Debug)]
pub struct Connection {
    pub user: String,
    pub host: String,
    pub port: u16,
    pub auth: Auth,
    pub known_hosts: Option<PathBuf>,
    /// The program ssh.exe runs to ask for the password: Fit itself.
    pub askpass: PathBuf,
    pub connect_timeout: u32,
    pub command_timeout: Duration,
}

pub fn valid_part(value: &str) -> bool {
    !value.is_empty() && !value.starts_with('-') && value.chars().all(|c| c.is_ascii_alphanumeric() || ".-_:".contains(c))
}

fn read_pipe(mut pipe: impl std::io::Read + Send + 'static) -> std::thread::JoinHandle<std::io::Result<Vec<u8>>> {
    std::thread::spawn(move || {
        let mut data = Vec::new();
        pipe.read_to_end(&mut data)?;
        Ok(data)
    })
}

fn path_option(name: &str, path: &Path) -> String {
    let raw = path.to_string_lossy();
    if raw.contains(char::is_whitespace) || raw.contains('"') { format!("{name}=\"{}\"", raw.replace('"', "\\\"")) } else { format!("{name}={raw}") }
}

impl Connection {
    pub fn new(user: &str, host: &str, auth: Auth, data: Option<&Path>) -> Result<Self> {
        if !valid_part(user) || !valid_part(host) {
            return Err("Enter the Steam Deck's address and user name in Settings → Steam Deck.".into());
        }
        Ok(Self {
            user: user.into(),
            host: host.into(),
            port: 22,
            auth,
            known_hosts: data.map(|dir| dir.join(KNOWN_HOSTS)),
            askpass: std::env::current_exe().unwrap_or_default(),
            connect_timeout: 8,
            command_timeout: Duration::from_secs(120),
        })
    }

    /// The connection Fit uses for the current settings.
    pub fn from_settings(user: &str, host: &str) -> Result<Self> {
        let data = crate::cli::data_dir();
        let auth = match crate::settings::current().deck_auth {
            crate::settings::DeckAuth::Password => Auth::Password(CREDENTIAL.into()),
            crate::settings::DeckAuth::Key => Auth::Key(data.as_deref().map(|dir| dir.join(KEY_FILE)).ok_or("The app data folder is not available.")?),
            crate::settings::DeckAuth::Agent => Auth::Agent,
        };
        Self::new(user, host, auth, data.as_deref())
    }

    pub fn target(&self) -> String {
        format!("{}@{}", self.user, self.host)
    }

    /// Every option passed to ssh.exe, before the target and the command.
    pub fn args(&self) -> Vec<String> {
        let mut args: Vec<String> = Vec::new();
        let mut option = |value: String| {
            args.push("-o".into());
            args.push(value);
        };
        option(format!("ConnectTimeout={}", self.connect_timeout));
        option("ServerAliveInterval=5".into());
        option("ServerAliveCountMax=3".into());
        option("StrictHostKeyChecking=accept-new".into());
        if let Some(file) = &self.known_hosts {
            option(path_option("UserKnownHostsFile", file));
            option(if cfg!(windows) { "GlobalKnownHostsFile=NUL" } else { "GlobalKnownHostsFile=/dev/null" }.into());
        }
        match &self.auth {
            Auth::Agent => option("BatchMode=yes".into()),
            Auth::Key(key) => {
                option("BatchMode=yes".into());
                option(path_option("IdentityFile", key));
                option("IdentitiesOnly=yes".into());
                option("IdentityAgent=none".into());
                option("PreferredAuthentications=publickey".into());
            }
            Auth::Password(_) => {
                option("BatchMode=no".into());
                option("PreferredAuthentications=password,keyboard-interactive".into());
                option("PubkeyAuthentication=no".into());
                option("NumberOfPasswordPrompts=1".into());
                option("IdentityAgent=none".into());
            }
        }
        args.push("-p".into());
        args.push(self.port.to_string());
        args
    }

    /// Environment for ssh.exe. Only the password sign-in needs any: SSH_ASKPASS points at Fit.
    pub fn envs(&self) -> Vec<(String, String)> {
        match &self.auth {
            Auth::Password(target) => vec![
                ("SSH_ASKPASS".into(), self.askpass.display().to_string()),
                ("SSH_ASKPASS_REQUIRE".into(), "force".into()),
                ("DISPLAY".into(), "fit:0".into()),
                (ASKPASS_ENV.into(), target.clone()),
            ],
            _ => Vec::new(),
        }
    }

    /// Runs one shell command on the Deck, with `input` on its standard input.
    pub fn run(&self, script: &str, input: &[u8]) -> Result<Vec<u8>> {
        let mut command = crate::steam::hidden(crate::platform::SSH);
        command.args(self.args()).arg(self.target()).arg(script);
        for (key, value) in self.envs() {
            command.env(key, value);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|error| format!("OpenSSH could not start: {error}"))?;
        let mut stdin = child.stdin.take().ok_or("OpenSSH has no input.")?;
        let input = input.to_vec();
        std::thread::spawn(move || {
            let _ = stdin.write_all(&input);
        });
        let stdout = read_pipe(child.stdout.take().ok_or("OpenSSH has no output.")?);
        let stderr = read_pipe(child.stderr.take().ok_or("OpenSSH has no error stream.")?);
        let start = std::time::Instant::now();
        let status = loop {
            if let Some(status) = child.try_wait()? {
                break status;
            }
            if start.elapsed() >= self.command_timeout {
                let _ = child.kill();
                let _ = child.wait();
                return Err(format!("The Steam Deck did not answer within {} seconds.", self.command_timeout.as_secs()).into());
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let output = std::process::Output { status, stdout: stdout.join().map_err(|_| "OpenSSH output stopped.")??, stderr: stderr.join().map_err(|_| "OpenSSH errors stopped.")?? };
        if output.status.success() {
            return Ok(output.stdout);
        }
        Err(explain(&String::from_utf8_lossy(&output.stderr), &self.auth, &self.host).into())
    }
    /// Runs one shell command on the Deck and streams its standard input from `feed`, for game files.
    /// There is no overall time limit (a copy can take an hour); a dead link is noticed by the
    /// keep-alive within about 15 seconds. Fast ciphers and no compression keep the link saturated.
    pub fn stream(&self, script: &str, feed: &mut dyn FnMut(&mut dyn Write) -> Result<()>) -> Result<Vec<u8>> {
        let mut command = crate::steam::hidden(crate::platform::SSH);
        command.args(self.args()).args(["-o", "Compression=no", "-c", "aes128-gcm@openssh.com,chacha20-poly1305@openssh.com,aes256-gcm@openssh.com,aes128-ctr"]).arg(self.target()).arg(script);
        for (key, value) in self.envs() {
            command.env(key, value);
        }
        let mut child = command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|error| format!("OpenSSH could not start: {error}"))?;
        let stdout = read_pipe(child.stdout.take().ok_or("OpenSSH has no output.")?);
        let stderr = read_pipe(child.stderr.take().ok_or("OpenSSH has no error stream.")?);
        let written = match child.stdin.take() {
            Some(stdin) => {
                let mut writer = std::io::BufWriter::with_capacity(1024 * 1024, stdin);
                feed(&mut writer).and_then(|()| writer.flush().map_err(|error| error.to_string().into()))
            }
            None => Err("OpenSSH has no input.".into()),
        };
        if let Err(error) = &written
            && error == crate::steps::CANCELLED
        {
            let _ = child.kill();
            let _ = child.wait();
            return written.map(|()| Vec::new());
        }
        let status = child.wait().map_err(|error| format!("OpenSSH stopped: {error}"))?;
        let (out, err) = (stdout.join().map_err(|_| "OpenSSH output stopped.")??, stderr.join().map_err(|_| "OpenSSH errors stopped.")??);
        if status.success() && written.is_ok() {
            return Ok(out);
        }
        let stderr = String::from_utf8_lossy(&err);
        if stderr.trim().is_empty() {
            // No word from ssh: the link was cut (Wi-Fi gone, Deck asleep, ssh ended) mid-transfer.
            let cause = written.err().map_or_else(|| format!("ssh ended with {status}"), |error| error.to_string());
            return Err(format!("The connection to the Deck dropped before the copy finished ({cause})").into());
        }
        Err(explain(&stderr, &self.auth, &self.host).into())
    }
}

/// Turns ssh.exe's error output into one plain sentence. The raw message stays in brackets for Details.
pub fn explain(stderr: &str, auth: &Auth, host: &str) -> String {
    let error = stderr.lines().map(str::trim).filter(|line| !line.is_empty() && !line.starts_with("Warning: Permanently added")).collect::<Vec<_>>().join(" ");
    let lower = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| lower.contains(word));
    if has(&["remote host identification has changed", "host key verification failed", "host key for"]) {
        return format!("The Deck's host key changed since Fit last connected. If you reinstalled or reset the Deck, choose Trust the new key in Set up connection. ({error})");
    }
    if has(&["could not resolve hostname", "name or service not known", "no such host"]) {
        return format!("Fit could not find {host} on the network. Check the address, or use Find my Deck. ({error})");
    }
    if has(&["connection refused"]) {
        return format!("The Deck refused the connection: SSH is not turned on there. In Desktop Mode, run sudo systemctl enable --now sshd in Konsole. ({error})");
    }
    if has(&["timed out", "no route to host", "network is unreachable", "host is down"]) {
        return format!("The Steam Deck is not reachable. It may be asleep or on another network. ({error})");
    }
    if has(&["permission denied", "too many authentication failures", "agent refused", "no identities", "authentication failed"]) {
        return match auth {
            Auth::Password(_) => format!("The Deck did not accept the password. Enter it again in Set up connection. ({error})"),
            Auth::Key(_) => format!("The Deck did not accept Fit's key. Install it again with Use a key instead in Set up connection. ({error})"),
            Auth::Agent => format!("The SSH agent did not provide a key for the Deck. Unlock Bitwarden and try again. ({error})"),
        };
    }
    if has(&["no space left on device"]) {
        return format!("The Deck ran out of space. Free some space there and send the game again; what was already copied is kept. ({error})");
    }
    if has(&["connection reset", "connection closed", "kex_exchange_identification", "broken pipe"]) {
        return format!("The Deck closed the connection. Try again in a moment. ({error})");
    }
    format!("The Deck command failed: {error}")
}

/// The askpass side: ssh.exe starts Fit with FIT_ASKPASS set and a prompt; Fit prints the stored password.
pub fn askpass(target: &str, prompt: &str) -> i32 {
    let lower = prompt.to_lowercase();
    if lower.contains("yes/no") || lower.contains("fingerprint") {
        // Never confirm a host key through askpass; the known_hosts policy handles that.
        println!("no");
        return 0;
    }
    match crate::credentials::load_from(target) {
        Some((_, password)) if !password.is_empty() => {
            let mut out = std::io::stdout().lock();
            let _ = out.write_all(password.as_bytes());
            let _ = out.write_all(b"\n");
            0
        }
        _ => 1,
    }
}

pub fn save_password(user: &str, password: &str) -> Result<()> {
    if password.is_empty() {
        return Err("Enter the Deck password.".into());
    }
    crate::credentials::save_to(CREDENTIAL, user, password)
}

pub fn has_password() -> bool {
    crate::credentials::load_from(CREDENTIAL).is_some_and(|(_, password)| !password.is_empty())
}

pub fn forget_password() -> Result<()> {
    crate::credentials::delete_from(CREDENTIAL)
}

/// Creates Fit's own key pair if it does not exist yet and returns the public key line.
pub fn ensure_key(key: &Path) -> Result<String> {
    if !key.exists() {
        if let Some(parent) = key.parent() {
            std::fs::create_dir_all(parent).text()?;
        }
        let output = crate::steam::hidden(crate::platform::KEYGEN)
            .args(["-q", "-t", "ed25519", "-N", "", "-C", "fit-steam-importer"])
            .arg("-f")
            .arg(key)
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("ssh-keygen could not start: {error}"))?;
        if !output.status.success() {
            return Err(format!("ssh-keygen could not create a key: {}", String::from_utf8_lossy(&output.stderr).trim()).into());
        }
    }
    let public = std::fs::read_to_string(key.with_extension("pub")).text()?;
    let line = public.trim().to_owned();
    if !line.starts_with("ssh-ed25519 ") {
        return Err("Fit's public key looks damaged. Delete deck_ed25519 in the app data folder and try again.".into());
    }
    Ok(line)
}

/// The Deck-side command that adds a public key to authorized_keys once, like ssh-copy-id.
pub fn install_key_script(public: &str) -> Result<String> {
    if !public.starts_with("ssh-ed25519 ") || public.contains('\'') || public.contains('\n') {
        return Err("Fit's public key looks damaged.".into());
    }
    Ok(format!(
        "umask 077; mkdir -p \"$HOME/.ssh\" && touch \"$HOME/.ssh/authorized_keys\" && (grep -qxF '{public}' \"$HOME/.ssh/authorized_keys\" || printf '%s\\n' '{public}' >> \"$HOME/.ssh/authorized_keys\") && chmod 700 \"$HOME/.ssh\" && chmod 600 \"$HOME/.ssh/authorized_keys\" && echo installed"
    ))
}

/// Installs Fit's key with a password connection, then checks that the key alone signs in.
pub fn use_key(password: &Connection, key: &Path) -> Result<()> {
    let public = ensure_key(key)?;
    let reply = password.run(&install_key_script(&public)?, &[])?;
    if String::from_utf8_lossy(&reply).trim() != "installed" {
        return Err("The Deck did not confirm that the key was installed.".into());
    }
    let keyed = Connection { auth: Auth::Key(key.to_owned()), ..password.clone() };
    let check = keyed.run("echo ok", &[])?;
    if String::from_utf8_lossy(&check).trim() != "ok" {
        return Err("Fit's key was installed but did not sign in.".into());
    }
    Ok(())
}

/// Forgets the Deck's old host key so the next connection trusts the new one.
pub fn trust_new_key(known_hosts: &Path, host: &str, port: u16) -> Result<()> {
    if !known_hosts.exists() {
        return Ok(());
    }
    let name = if port == 22 { host.to_owned() } else { format!("[{host}]:{port}") };
    let output =
        crate::steam::hidden(crate::platform::KEYGEN).arg("-R").arg(&name).arg("-f").arg(known_hosts).stdin(Stdio::null()).output().map_err(|error| format!("ssh-keygen could not start: {error}"))?;
    if !output.status.success() {
        return Err(format!("Fit could not forget the old host key: {}", String::from_utf8_lossy(&output.stderr).trim()).into());
    }
    let _ = std::fs::remove_file(known_hosts.with_extension("old"));
    Ok(())
}

/// Looks for the Deck by its usual network name. Returns the name when it resolves.
pub fn discover(timeout: Duration) -> Option<String> {
    use std::net::ToSocketAddrs;
    let (done, found) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let ok = ("steamdeck.local", 22).to_socket_addrs().is_ok_and(|mut addresses| addresses.next().is_some());
        let _ = done.send(ok);
    });
    found.recv_timeout(timeout).ok().filter(|ok| *ok).map(|_| "steamdeck.local".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn connection(auth: Auth) -> Connection {
        let mut connection = Connection::new("deck", "steamdeck.local", auth, Some(Path::new(r"C:\Data"))).unwrap();
        connection.askpass = PathBuf::from(r"C:\Fit\Fit Steam Importer.exe");
        connection
    }

    #[test]
    fn agent_sign_in_never_prompts() {
        let args = connection(Auth::Agent).args().join(" ");
        assert!(args.contains("BatchMode=yes") && args.contains("StrictHostKeyChecking=accept-new"));
        assert!(args.contains(&format!("UserKnownHostsFile={}", Path::new(r"C:\Data").join(KNOWN_HOSTS).display())));
        assert!(connection(Auth::Agent).envs().is_empty());
    }

    #[test]
    fn password_sign_in_asks_fit_and_never_uses_keys() {
        let password = connection(Auth::Password(CREDENTIAL.into()));
        let args = password.args().join(" ");
        assert!(args.contains("BatchMode=no") && args.contains("PubkeyAuthentication=no") && args.contains("NumberOfPasswordPrompts=1"));
        let envs = password.envs();
        assert!(envs.contains(&("SSH_ASKPASS".into(), r"C:\Fit\Fit Steam Importer.exe".into())));
        assert!(envs.contains(&("SSH_ASKPASS_REQUIRE".into(), "force".into())));
        assert!(envs.contains(&(ASKPASS_ENV.into(), CREDENTIAL.into())));
        assert!(!format!("{args} {envs:?}").to_lowercase().contains("secret"), "the password itself is never on the command line or in the environment");
    }

    #[test]
    fn key_sign_in_uses_only_fits_key() {
        let args = connection(Auth::Key(PathBuf::from(r"C:\Data\deck_ed25519"))).args().join(" ");
        assert!(args.contains(r"IdentityFile=C:\Data\deck_ed25519") && args.contains("IdentitiesOnly=yes") && args.contains("IdentityAgent=none"));
    }

    #[test]
    fn addresses_with_shell_characters_are_refused() {
        assert!(Connection::new("deck", "steamdeck.local; rm -rf /", Auth::Agent, None).is_err());
        assert!(Connection::new("de ck", "steamdeck.local", Auth::Agent, None).is_err());
    }

    #[test]
    fn ssh_errors_become_plain_sentences() {
        let password = Auth::Password(CREDENTIAL.into());
        let cases = [
            ("ssh: Could not resolve hostname steamdeck.local: No such host is known.", &Auth::Agent, "could not find steamdeck.local"),
            ("ssh: connect to host 10.0.0.2 port 22: Connection refused", &Auth::Agent, "SSH is not turned on"),
            ("deck@10.0.0.2: Permission denied (publickey,password).", &password, "did not accept the password"),
            ("deck@10.0.0.2: Permission denied (publickey).", &Auth::Agent, "SSH agent did not provide a key"),
            ("@@@ WARNING: REMOTE HOST IDENTIFICATION HAS CHANGED! @@@\nHost key verification failed.", &Auth::Agent, "host key changed"),
            ("ssh: connect to host 10.0.0.2 port 22: Connection timed out", &Auth::Agent, "not reachable"),
            ("kex_exchange_identification: read: Connection reset", &Auth::Agent, "closed the connection"),
            ("bash: line 1: nope: command not found", &Auth::Agent, "The Deck command failed"),
        ];
        for (stderr, auth, expected) in cases {
            let message = explain(stderr, auth, "steamdeck.local");
            assert!(message.contains(expected), "{stderr} -> {message}");
            assert!(message.contains(stderr.lines().last().unwrap().trim()), "the raw message is kept for Details");
        }
    }

    #[test]
    fn the_key_install_command_is_idempotent_and_refuses_odd_keys() {
        let script = install_key_script("ssh-ed25519 AAAAC3Nza fit-steam-importer").unwrap();
        assert!(script.contains("grep -qxF") && script.contains("chmod 600") && script.ends_with("echo installed"));
        assert!(install_key_script("ssh-ed25519 AAAA'; rm -rf ~; '").is_err());
        assert!(install_key_script("ssh-rsa AAAA").is_err());
    }

    #[test]
    fn askpass_never_confirms_a_host_key() {
        assert_eq!(askpass("Fit Steam Importer/Nothing-here", "Are you sure you want to continue connecting (yes/no/[fingerprint])?"), 0);
        assert_eq!(askpass("Fit Steam Importer/Nothing-here-either", "deck@host's password:"), 1);
    }
}
