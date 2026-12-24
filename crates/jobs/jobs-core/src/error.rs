//! The crate error and its result alias.

use std::fmt;

/// Result type used by this crate.
pub type Result<T> = std::result::Result<T, JobError>;

/// Error type used by this crate.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobError {
    /// The supplied argument was invalid.
    InvalidArgument(String),
    /// A referenced job or artifact was not found.
    NotFound(String),
    /// A URI or path could not be interpreted safely.
    InvalidUri(String),
    /// An I/O operation failed.
    Io(String),
    /// The job was cancelled.
    Cancelled,
    /// The job failed.
    Failed(String),
    /// Shared job state could not be accessed.
    StateUnavailable(String),
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => write!(f, "invalid argument: {message}"),
            Self::NotFound(message) => write!(f, "not found: {message}"),
            Self::InvalidUri(uri) => write!(f, "invalid uri: {uri}"),
            Self::Io(message) => write!(f, "io error: {message}"),
            Self::Cancelled => write!(f, "job cancelled"),
            Self::Failed(message) => write!(f, "job failed: {message}"),
            Self::StateUnavailable(message) => write!(f, "job state unavailable: {message}"),
        }
    }
}

impl std::error::Error for JobError {}

impl From<std::io::Error> for JobError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error.to_string())
    }
}

impl JobError {
    pub(crate) fn failure_message(&self) -> String {
        match self {
            Self::InvalidArgument(message)
            | Self::NotFound(message)
            | Self::InvalidUri(message)
            | Self::Io(message)
            | Self::Failed(message)
            | Self::StateUnavailable(message) => message.clone(),
            Self::Cancelled => "cancelled".to_string(),
        }
    }
}
