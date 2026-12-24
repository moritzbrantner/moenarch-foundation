//! Validated job progress.

use serde::{Deserialize, Serialize};

use crate::error::{JobError, Result};

/// Progress snapshot for a long-running job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobProgress {
    /// Completed units.
    pub completed: u64,
    /// Optional total units.
    pub total: Option<u64>,
    /// Unit label, for example `files`, `frames`, or `steps`.
    pub unit: String,
    /// Optional display message.
    pub message: Option<String>,
}

impl JobProgress {
    /// Creates a new progress snapshot.
    pub fn new(completed: u64, total: Option<u64>) -> Result<Self> {
        let progress = Self {
            completed,
            total,
            unit: "steps".to_string(),
            message: None,
        };
        progress.validate()?;
        Ok(progress)
    }

    /// Sets the progress unit.
    pub fn unit(mut self, unit: impl Into<String>) -> Result<Self> {
        let unit = unit.into();
        if unit.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "progress unit must not be empty".to_string(),
            ));
        }
        self.unit = unit;
        Ok(self)
    }

    /// Sets a display message.
    pub fn message(mut self, message: impl Into<String>) -> Self {
        self.message = Some(message.into());
        self
    }

    /// Returns the completed fraction when a total is known.
    pub fn fraction(&self) -> Option<f64> {
        let total = self.total?;
        if total == 0 {
            return None;
        }
        Some(self.completed as f64 / total as f64)
    }

    /// Returns the completed percent when a total is known.
    pub fn percent(&self) -> Option<f64> {
        self.fraction().map(|fraction| fraction * 100.0)
    }

    /// Validates this value.
    pub fn validate(&self) -> Result<()> {
        if let Some(total) = self.total {
            if total == 0 {
                return Err(JobError::InvalidArgument(
                    "progress total must be greater than zero".to_string(),
                ));
            }
            if self.completed > total {
                return Err(JobError::InvalidArgument(
                    "progress completed must not exceed total".to_string(),
                ));
            }
        }
        if self.unit.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "progress unit must not be empty".to_string(),
            ));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn progress_rejects_completed_above_total() {
        assert!(JobProgress::new(5, Some(4)).is_err());
    }
}
