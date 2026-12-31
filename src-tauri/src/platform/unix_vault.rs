//! Store the username and password together so neither is passed on a command line.
use crate::{Result, Text};

#[cfg(target_os = "macos")]
mod store {
    use super::*;
    use security_framework::passwords::{delete_generic_password, get_generic_password, set_generic_password};
    const SERVICE: &str = "local.fit.steamimporter";

    pub fn read(name: &str) -> Option<Vec<u8>> {
        get_generic_password(SERVICE, name).ok()
    }
    pub fn write(name: &str, data: &[u8]) -> Result<()> {
        set_generic_password(SERVICE, name, data).text()
    }
    pub fn delete(name: &str) -> Result<()> {
        match delete_generic_password(SERVICE, name) {
            Err(error) if error.code() == -25300 => Ok(()),
            result => result.text(),
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod store {
    use super::*;
    use std::{
        io::Write,
        process::{Command, Stdio},
    };

    fn command(action: &str, name: &str) -> Command {
        let mut cmd = Command::new("secret-tool");
        cmd.arg(action);
        if action == "store" {
            cmd.args(["--label", name]);
        }
        cmd.args(["application", "local.fit.steamimporter", "entry", name]).stderr(Stdio::null());
        cmd
    }

    pub fn read(name: &str) -> Option<Vec<u8>> {
        let output = command("lookup", name).output().ok()?;
        output.status.success().then_some(output.stdout)
    }
    pub fn write(name: &str, data: &[u8]) -> Result<()> {
        let mut child = command("store", name).stdin(Stdio::piped()).spawn().map_err(|_| "Install secret-tool (libsecret-tools) to save credentials.")?;
        let sent = child.stdin.take().ok_or("Cannot access secret-tool input.")?.write_all(data);
        let status = child.wait()?;
        sent?;
        if !status.success() {
            return Err("Unlock your login keyring to save credentials.".into());
        }
        Ok(())
    }
    pub fn delete(name: &str) -> Result<()> {
        if !command("clear", name).status()?.success() {
            return Err("Could not clear the login keyring entry.".into());
        }
        Ok(())
    }
}

pub fn load_from(name: &str) -> Option<(String, String)> {
    serde_json::from_slice(&store::read(name)?).ok()
}
pub fn save_to(name: &str, username: &str, password: &str) -> Result<()> {
    store::write(name, &serde_json::to_vec(&(username, password)).text()?)
}
pub fn delete_from(name: &str) -> Result<()> {
    store::delete(name)
}
