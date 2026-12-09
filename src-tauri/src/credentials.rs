use crate::Result;
use crate::Text;
use std::ptr::null_mut;
use windows_sys::Win32::Security::Credentials::{CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredDeleteW, CredFree, CredReadW, CredWriteW};

pub const TARGET: &str = "Fit Steam Importer/Vibepollo";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

pub const SGDB: &str = "Fit Steam Importer/SteamGridDB";

pub fn save(username: &str, password: &str) -> Result<()> {
    save_to(TARGET, username, password)
}
pub fn load() -> Option<(String, String)> {
    load_from(TARGET)
}
pub fn delete() -> Result<()> {
    delete_from(TARGET)
}

pub fn save_to(name: &str, username: &str, password: &str) -> Result<()> {
    let mut target = wide(name);
    let mut user = wide(username);
    let mut secret: Vec<u8> = password.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let credential = CREDENTIALW {
        Flags: 0,
        Type: CRED_TYPE_GENERIC,
        TargetName: target.as_mut_ptr(),
        Comment: null_mut(),
        LastWritten: unsafe { std::mem::zeroed() },
        CredentialBlobSize: u32::try_from(secret.len()).text()?,
        CredentialBlob: secret.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: null_mut(),
        TargetAlias: null_mut(),
        UserName: user.as_mut_ptr(),
    };
    if unsafe { CredWriteW(&raw const credential, 0) } == 0 {
        return Err(format!("Windows Credential Manager could not save the sign-in: {}", std::io::Error::last_os_error()).into());
    }
    Ok(())
}

pub fn load_from(name: &str) -> Option<(String, String)> {
    let target = wide(name);
    let mut found: *mut CREDENTIALW = null_mut();
    if unsafe { CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &raw mut found) } == 0 || found.is_null() {
        return None;
    }
    let result = unsafe {
        let credential = &*found;
        let user = if credential.UserName.is_null() {
            String::new()
        } else {
            let length = (0..usize::MAX).take_while(|offset| *credential.UserName.add(*offset) != 0).count();
            String::from_utf16_lossy(std::slice::from_raw_parts(credential.UserName, length))
        };
        let bytes = if credential.CredentialBlob.is_null() { &[][..] } else { std::slice::from_raw_parts(credential.CredentialBlob, credential.CredentialBlobSize as usize) };
        let units: Vec<u16> = bytes.as_chunks::<2>().0.iter().map(|pair| u16::from_le_bytes(*pair)).collect();
        (user, String::from_utf16_lossy(&units))
    };
    unsafe { CredFree(found.cast::<std::ffi::c_void>().cast_const()) };
    Some(result)
}

pub fn delete_from(name: &str) -> Result<()> {
    let target = wide(name);
    if unsafe { CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) } == 0 {
        let error = std::io::Error::last_os_error();
        if error.raw_os_error() != Some(1168) {
            return Err(error.into());
        }
    }
    Ok(())
}
