//! The one error type every command returns. It reaches the window as `{ kind, message }`:
//! `message` is the plain sentence shown to the user, `kind` lets the window treat a class of
//! errors alike (for example "busy" is a wait, not a failure).
use serde::{Serialize, Serializer, ser::SerializeStruct};

pub const BUSY: &str = "Wait for the current operation to finish.";

/// Every variant carries the sentence for the user, so an error reads like the text it used to be.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum AppError {
    /// Another job is running; try again when it ends.
    #[error("{0}")]
    Busy(String),
    #[error("{0}")]
    Io(String),
    #[error("{0}")]
    Json(String),
    #[error("{0}")]
    Network(String),
    /// Everything else, already worded for the user.
    #[error("{0}")]
    Message(String),
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(error: serde_json::Error) -> Self {
        Self::Json(error.to_string())
    }
}

impl From<reqwest::Error> for AppError {
    fn from(error: reqwest::Error) -> Self {
        Self::Network(error.to_string())
    }
}

impl From<tempfile::PersistError> for AppError {
    fn from(error: tempfile::PersistError) -> Self {
        Self::Io(error.to_string())
    }
}

impl From<tauri::Error> for AppError {
    fn from(error: tauri::Error) -> Self {
        Self::Message(error.to_string())
    }
}

impl<T> From<std::sync::PoisonError<T>> for AppError {
    fn from(error: std::sync::PoisonError<T>) -> Self {
        Self::Message(error.to_string())
    }
}

impl std::ops::Deref for AppError {
    type Target = str;
    fn deref(&self) -> &str {
        match self {
            Self::Busy(text) | Self::Io(text) | Self::Json(text) | Self::Network(text) | Self::Message(text) => text,
        }
    }
}

impl AppError {
    pub fn busy() -> Self {
        Self::Busy(BUSY.into())
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Busy(_) => "busy",
            Self::Io(_) => "io",
            Self::Json(_) => "json",
            Self::Network(_) => "network",
            Self::Message(_) => "message",
        }
    }
}

impl From<String> for AppError {
    fn from(message: String) -> Self {
        Self::Message(message)
    }
}

impl From<&str> for AppError {
    fn from(message: &str) -> Self {
        Self::Message(message.to_owned())
    }
}

impl From<AppError> for String {
    fn from(error: AppError) -> Self {
        error.to_string()
    }
}

impl PartialEq<&str> for AppError {
    fn eq(&self, other: &&str) -> bool {
        &**self == *other
    }
}

impl PartialEq<str> for AppError {
    fn eq(&self, other: &str) -> bool {
        &**self == other
    }
}

/// What the window receives for an `AppError`, for the generated bindings.
#[derive(Serialize, specta::Type)]
#[serde(rename = "AppError")]
pub struct ErrorShape {
    pub kind: String,
    pub message: String,
}

impl specta::Type for AppError {
    fn definition(types: &mut specta::Types) -> specta::datatype::DataType {
        ErrorShape::definition(types)
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        let mut error = serializer.serialize_struct("AppError", 2)?;
        error.serialize_field("kind", self.kind())?;
        error.serialize_field("message", &self.to_string())?;
        error.end()
    }
}

#[cfg(test)]
mod tests {
    use super::AppError;

    #[test]
    fn errors_reach_the_window_as_kind_and_message() {
        assert_eq!(serde_json::to_value(AppError::busy()).unwrap(), serde_json::json!({ "kind": "busy", "message": super::BUSY }));
        assert_eq!(serde_json::to_value(AppError::from("Choose an existing games folder.")).unwrap(), serde_json::json!({ "kind": "message", "message": "Choose an existing games folder." }));
        let io = AppError::from(std::io::Error::new(std::io::ErrorKind::NotFound, "missing"));
        assert_eq!((io.kind(), io.to_string().as_str()), ("io", "missing"));
    }
}
