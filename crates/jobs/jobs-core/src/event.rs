//! The events a tracker records and the filter for reading them.

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::job_artifact::JobArtifact;
use crate::log::JobLogEntry;
use crate::manifest::JobStatus;
use crate::progress::JobProgress;
use crate::spec::JobId;

/// Change kind recorded in a job event stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum JobEventKind {
    /// Lifecycle status changed.
    StatusChanged {
        /// New status.
        status: JobStatus,
        /// Optional status message.
        message: Option<String>,
    },
    /// Progress was updated.
    Progress(JobProgress),
    /// Log entry was appended.
    Log(JobLogEntry),
    /// Artifact was appended.
    Artifact(JobArtifact),
    /// Metadata was added or replaced.
    Metadata { key: String, value: String },
}

/// Ordered event emitted for a job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobEvent {
    /// Job identifier.
    pub job_id: JobId,
    /// Monotonic tracker-local sequence number.
    pub sequence: u64,
    /// Event timestamp.
    pub timestamp: Timestamp,
    /// Event payload.
    pub kind: JobEventKind,
}

/// Filter used to replay a subset of a job event stream.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobEventFilter {
    /// Return events after this sequence number.
    pub after_sequence: Option<u64>,
    /// Optional event kind name such as `status`, `progress`, `log`, `artifact`, or `metadata`.
    pub kind: Option<String>,
}

pub(crate) fn event_kind_name(kind: &JobEventKind) -> &'static str {
    match kind {
        JobEventKind::StatusChanged { .. } => "status",
        JobEventKind::Progress(_) => "progress",
        JobEventKind::Log(_) => "log",
        JobEventKind::Artifact(_) => "artifact",
        JobEventKind::Metadata { .. } => "metadata",
    }
}
