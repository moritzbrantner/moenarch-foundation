//! Job identity and the specification a job is created from.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::error::{JobError, Result};
use crate::metadata::insert_metadata;

/// Stable identifier for a job.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct JobId(String);

impl JobId {
    /// Creates a new identifier.
    pub fn new(value: impl Into<String>) -> Result<Self> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "job id must not be empty".to_string(),
            ));
        }
        Ok(Self(value))
    }

    /// Returns this identifier as a string slice.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for JobId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// User-facing job definition.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSpec {
    /// Stable job identifier.
    pub id: JobId,
    /// Human-readable job name.
    pub name: String,
    /// Optional job kind for filtering and routing.
    pub kind: Option<String>,
    /// Caller-defined metadata.
    pub metadata: BTreeMap<String, String>,
}

impl JobSpec {
    /// Creates a new job definition.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Result<Self> {
        let name = name.into();
        if name.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "job name must not be empty".to_string(),
            ));
        }
        Ok(Self {
            id: JobId::new(id)?,
            name,
            kind: None,
            metadata: BTreeMap::new(),
        })
    }

    /// Sets the optional job kind.
    pub fn with_kind(mut self, kind: impl Into<String>) -> Result<Self> {
        let kind = kind.into();
        if kind.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "job kind must not be empty".to_string(),
            ));
        }
        self.kind = Some(kind);
        Ok(self)
    }

    /// Adds caller-defined metadata.
    pub fn with_metadata(
        mut self,
        key: impl Into<String>,
        value: impl Into<String>,
    ) -> Result<Self> {
        insert_metadata(&mut self.metadata, key, value)?;
        Ok(self)
    }
}
