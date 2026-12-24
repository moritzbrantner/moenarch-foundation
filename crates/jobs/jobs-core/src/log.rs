//! Log entries a job records.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::error::{JobError, Result};

/// Severity for a job log entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobLogLevel {
    /// Verbose diagnostic message.
    Debug,
    /// Informational message.
    Info,
    /// Warning message.
    Warn,
    /// Error message.
    Error,
}

/// Structured log entry emitted by a job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobLogEntry {
    /// Timestamp for the entry.
    pub timestamp: Timestamp,
    /// Entry severity.
    pub level: JobLogLevel,
    /// Log message.
    pub message: String,
}

impl JobLogEntry {
    /// Creates a new log entry.
    pub fn new(level: JobLogLevel, message: impl Into<String>) -> Result<Self> {
        let message = message.into();
        if message.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "log message must not be empty".to_string(),
            ));
        }
        Ok(Self {
            timestamp: Timestamp::now(),
            level,
            message,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Timestamps written by the chrono-based 0.1 line (RFC 3339 UTC with
    /// `Z` and 0, 3, 6 or 9 fractional digits) must keep deserializing.
    #[test]
    fn chrono_era_timestamps_still_deserialize() {
        for (text, nanos) in [
            ("2026-12-01T12:34:56Z", 0),
            ("2026-12-01T12:34:56.123Z", 123_000_000),
            ("2026-12-01T12:34:56.123456Z", 123_456_000),
            ("2026-12-01T12:34:56.123456789Z", 123_456_789),
        ] {
            let entry: JobLogEntry = serde_json::from_value(serde_json::json!({
                "timestamp": text,
                "level": "info",
                "message": "fixture",
            }))
            .unwrap_or_else(|error| panic!("{text}: {error}"));
            assert_eq!(entry.timestamp.as_second(), 1_796_128_496, "{text}");
            assert_eq!(entry.timestamp.subsec_nanosecond(), nanos, "{text}");

            // jiff writes minimal fractional digits; the result still parses
            // back to the same instant.
            let written = serde_json::to_value(&entry).expect("serialize");
            let reread: JobLogEntry = serde_json::from_value(written).expect("reread");
            assert_eq!(reread.timestamp, entry.timestamp, "{text}");
        }
    }
}
