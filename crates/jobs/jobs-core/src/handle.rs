//! Access to one tracked job: for its owner, and for the code doing its work.

use std::collections::BTreeMap;

use crate::cancellation::CancellationToken;
use crate::error::Result;
use crate::event::JobEventKind;
use crate::job_artifact::JobArtifact;
use crate::log::{JobLogEntry, JobLogLevel};
use crate::manifest::JobStatus;
use crate::metadata::insert_metadata;
use crate::progress::JobProgress;
use crate::spec::JobId;
use crate::tracker::JobTracker;

/// Handle for controlling one tracked job.
#[derive(Debug, Clone)]
pub struct JobHandle {
    pub(crate) id: JobId,
    pub(crate) token: CancellationToken,
    pub(crate) tracker: JobTracker,
}

impl JobHandle {
    /// Returns the job id.
    pub fn id(&self) -> &JobId {
        &self.id
    }

    /// Returns the cancellation token.
    pub fn cancellation_token(&self) -> CancellationToken {
        self.token.clone()
    }

    /// Creates a reporting context for worker code.
    pub fn context(&self) -> JobContext {
        JobContext {
            id: self.id.clone(),
            token: self.token.clone(),
            tracker: self.tracker.clone(),
        }
    }

    /// Requests cancellation for this job.
    pub fn request_cancel(&self) -> Result<()> {
        self.token.cancel();
        self.tracker.request_cancel(&self.id)
    }

    /// Marks this job as running.
    pub fn mark_running(&self) -> Result<()> {
        self.tracker.mark_running(&self.id, &self.token)
    }

    /// Marks this job as succeeded.
    pub fn mark_succeeded(&self) -> Result<()> {
        self.tracker.emit(
            &self.id,
            JobEventKind::StatusChanged {
                status: JobStatus::Succeeded,
                message: None,
            },
        )
    }

    /// Marks this job as cancelled.
    pub fn mark_cancelled(&self, message: Option<String>) -> Result<()> {
        self.tracker.emit(
            &self.id,
            JobEventKind::StatusChanged {
                status: JobStatus::Cancelled,
                message,
            },
        )
    }

    /// Marks this job as failed.
    pub fn mark_failed(&self, message: impl Into<String>) -> Result<()> {
        self.tracker.emit(
            &self.id,
            JobEventKind::StatusChanged {
                status: JobStatus::Failed,
                message: Some(message.into()),
            },
        )
    }
}

/// Reporting context passed to worker code.
#[derive(Debug, Clone)]
pub struct JobContext {
    id: JobId,
    token: CancellationToken,
    tracker: JobTracker,
}

impl JobContext {
    /// Returns the job id.
    pub fn id(&self) -> &JobId {
        &self.id
    }

    /// Returns whether cancellation has been requested.
    pub fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }

    /// Returns `JobError::Cancelled` when cancellation has been requested.
    pub fn check_cancelled(&self) -> Result<()> {
        self.token.check_cancelled()
    }

    /// Updates progress.
    pub fn progress(&self, progress: JobProgress) -> Result<()> {
        progress.validate()?;
        self.tracker
            .emit(&self.id, JobEventKind::Progress(progress))
    }

    /// Appends a log entry.
    pub fn log(&self, level: JobLogLevel, message: impl Into<String>) -> Result<()> {
        self.tracker.emit(
            &self.id,
            JobEventKind::Log(JobLogEntry::new(level, message)?),
        )
    }

    /// Appends a debug log entry.
    pub fn debug(&self, message: impl Into<String>) -> Result<()> {
        self.log(JobLogLevel::Debug, message)
    }

    /// Appends an informational log entry.
    pub fn info(&self, message: impl Into<String>) -> Result<()> {
        self.log(JobLogLevel::Info, message)
    }

    /// Appends a warning log entry.
    pub fn warn(&self, message: impl Into<String>) -> Result<()> {
        self.log(JobLogLevel::Warn, message)
    }

    /// Appends an error log entry.
    pub fn error(&self, message: impl Into<String>) -> Result<()> {
        self.log(JobLogLevel::Error, message)
    }

    /// Appends an artifact record.
    pub fn artifact(&self, artifact: JobArtifact) -> Result<()> {
        artifact.validate()?;
        self.tracker
            .emit(&self.id, JobEventKind::Artifact(artifact))
    }

    /// Adds or replaces metadata.
    pub fn metadata(&self, key: impl Into<String>, value: impl Into<String>) -> Result<()> {
        let mut metadata = BTreeMap::new();
        insert_metadata(&mut metadata, key, value)?;
        let (key, value) = metadata.into_iter().next().expect("metadata was inserted");
        self.tracker
            .emit(&self.id, JobEventKind::Metadata { key, value })
    }
}
