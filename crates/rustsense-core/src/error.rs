use thiserror::Error;

pub type Result<T> = std::result::Result<T, RustSenseError>;

#[derive(Debug, Error)]
pub enum RustSenseError {
    #[error("hardware backend unavailable: {0}")]
    BackendUnavailable(String),

    #[error("feature not supported on this hardware: {0}")]
    UnsupportedFeature(String),

    #[error("protocol error: {0}")]
    Protocol(String),

    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),

    #[error("safety guard rejected command: {0}")]
    SafetyViolation(String),

    #[error("elevation required for operation: {0}")]
    PermissionDenied(String),

    #[error("command failed (code {code}): {message}")]
    CommandFailed { code: i32, message: String },

    #[error("profile not found: {0}")]
    ProfileNotFound(String),
}

