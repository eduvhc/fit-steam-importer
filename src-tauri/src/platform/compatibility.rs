use crate::Result;
use std::path::Path;

pub fn admin_flags(_: &Path) -> Result<(bool, bool)> {
    Ok((false, false))
}
pub fn check(_: &Path) -> Result<()> {
    Ok(())
}
pub fn clear_user_flag(_: &Path) -> Result<String> {
    Err("Administrator compatibility flags only apply on Windows.".into())
}
