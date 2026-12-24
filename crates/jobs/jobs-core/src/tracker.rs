//! In-memory job state: snapshots and the events that change them.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::cancellation::CancellationToken;
use crate::error::{JobError, Result};
use crate::event::{event_kind_name, JobEvent, JobEventFilter, JobEventKind};
use crate::handle::JobHandle;
use crate::job_artifact::JobArtifact;
use crate::log::JobLogEntry;
use crate::manifest::{JobFailure, JobStatus};
use crate::progress::JobProgress;
use crate::spec::{JobId, JobSpec};

/// Filter used to list matching job snapshots.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JobListFilter {
    /// Optional lifecycle status filter.
    pub status: Option<JobStatus>,
    /// Optional job kind filter.
    pub kind: Option<String>,
    /// Metadata key/value pairs that must all match.
    #[serde(default)]
    pub metadata: BTreeMap<String, String>,
}

/// Snapshot of tracked job state.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobSnapshot {
    /// Job definition.
    pub spec: JobSpec,
    /// Current status.
    pub status: JobStatus,
    /// Latest progress value.
    pub progress: Option<JobProgress>,
    /// Recent log entries retained by this tracker.
    pub logs: Vec<JobLogEntry>,
    /// Artifact records produced by this job.
    pub artifacts: Vec<JobArtifact>,
    /// Job creation timestamp.
    pub created_at: Timestamp,
    /// Job start timestamp.
    pub started_at: Option<Timestamp>,
    /// Terminal timestamp.
    pub finished_at: Option<Timestamp>,
    /// Failure details when status is failed.
    pub failure: Option<JobFailure>,
    /// Mutable caller-defined metadata.
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone)]
struct JobRecord {
    snapshot: JobSnapshot,
    events: Vec<JobEvent>,
}

#[derive(Debug, Default)]
struct JobTrackerInner {
    jobs: BTreeMap<JobId, JobRecord>,
    next_sequence: u64,
}

/// In-memory tracker for job snapshots and event history.
#[derive(Debug, Clone, Default)]
pub struct JobTracker {
    inner: Arc<Mutex<JobTrackerInner>>,
}

impl JobTracker {
    /// Creates an empty tracker.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates and tracks a queued job.
    pub fn create(&self, spec: JobSpec) -> Result<JobHandle> {
        let mut inner = self.lock()?;
        if inner.jobs.contains_key(&spec.id) {
            return Err(JobError::InvalidArgument(format!(
                "job `{}` already exists",
                spec.id
            )));
        }

        let token = CancellationToken::new();
        let now = Timestamp::now();
        let snapshot = JobSnapshot {
            metadata: spec.metadata.clone(),
            spec: spec.clone(),
            status: JobStatus::Queued,
            progress: None,
            logs: Vec::new(),
            artifacts: Vec::new(),
            created_at: now,
            started_at: None,
            finished_at: None,
            failure: None,
        };
        let event = inner.new_event(
            spec.id.clone(),
            JobEventKind::StatusChanged {
                status: JobStatus::Queued,
                message: None,
            },
        );
        inner.jobs.insert(
            spec.id.clone(),
            JobRecord {
                snapshot,
                events: vec![event],
            },
        );

        Ok(JobHandle {
            id: spec.id,
            token,
            tracker: self.clone(),
        })
    }

    /// Returns a snapshot for a job.
    pub fn snapshot(&self, id: &JobId) -> Result<Option<JobSnapshot>> {
        Ok(self
            .lock()?
            .jobs
            .get(id)
            .map(|record| record.snapshot.clone()))
    }

    /// Lists all tracked job snapshots.
    pub fn snapshots(&self) -> Result<Vec<JobSnapshot>> {
        Ok(self
            .lock()?
            .jobs
            .values()
            .map(|record| record.snapshot.clone())
            .collect())
    }

    /// Lists snapshots matching a status, kind, and metadata filter.
    pub fn query_snapshots(&self, filter: JobListFilter) -> Result<Vec<JobSnapshot>> {
        Ok(self
            .lock()?
            .jobs
            .values()
            .filter(|record| snapshot_matches_filter(&record.snapshot, &filter))
            .map(|record| record.snapshot.clone())
            .collect())
    }

    /// Returns the ordered event history for a job.
    pub fn events(&self, id: &JobId) -> Result<Vec<JobEvent>> {
        Ok(self
            .lock()?
            .jobs
            .get(id)
            .map(|record| record.events.clone())
            .unwrap_or_default())
    }

    /// Returns a filtered ordered event history for a job.
    pub fn events_filtered(&self, id: &JobId, filter: JobEventFilter) -> Result<Vec<JobEvent>> {
        Ok(self
            .events(id)?
            .into_iter()
            .filter(|event| {
                filter
                    .after_sequence
                    .is_none_or(|sequence| event.sequence > sequence)
            })
            .filter(|event| {
                filter
                    .kind
                    .as_deref()
                    .is_none_or(|kind| event_kind_name(&event.kind) == kind)
            })
            .collect())
    }

    pub(crate) fn emit(&self, id: &JobId, kind: JobEventKind) -> Result<()> {
        self.lock()?.emit(id, kind)
    }

    pub(crate) fn request_cancel(&self, id: &JobId) -> Result<()> {
        let mut inner = self.lock()?;
        let status = inner
            .jobs
            .get(id)
            .ok_or_else(|| JobError::InvalidArgument(format!("unknown job `{id}`")))?
            .snapshot
            .status;

        match status {
            JobStatus::Queued => inner.emit(
                id,
                JobEventKind::StatusChanged {
                    status: JobStatus::Cancelled,
                    message: Some("cancelled before start".to_string()),
                },
            ),
            JobStatus::Running => inner.emit(
                id,
                JobEventKind::StatusChanged {
                    status: JobStatus::Cancelling,
                    message: Some("cancellation requested".to_string()),
                },
            ),
            JobStatus::Cancelling
            | JobStatus::Succeeded
            | JobStatus::Failed
            | JobStatus::Cancelled => Ok(()),
        }
    }

    pub(crate) fn mark_running(&self, id: &JobId, token: &CancellationToken) -> Result<()> {
        let mut inner = self.lock()?;
        let status = inner
            .jobs
            .get(id)
            .ok_or_else(|| JobError::InvalidArgument(format!("unknown job `{id}`")))?
            .snapshot
            .status;

        match status {
            JobStatus::Queued if token.is_cancelled() => {
                inner.emit(
                    id,
                    JobEventKind::StatusChanged {
                        status: JobStatus::Cancelled,
                        message: Some("cancelled before start".to_string()),
                    },
                )?;
                Err(JobError::Cancelled)
            }
            JobStatus::Queued => inner.emit(
                id,
                JobEventKind::StatusChanged {
                    status: JobStatus::Running,
                    message: None,
                },
            ),
            JobStatus::Cancelling => {
                inner.emit(
                    id,
                    JobEventKind::StatusChanged {
                        status: JobStatus::Cancelled,
                        message: Some("cancelled before start".to_string()),
                    },
                )?;
                Err(JobError::Cancelled)
            }
            JobStatus::Cancelled => Err(JobError::Cancelled),
            JobStatus::Running => Ok(()),
            JobStatus::Succeeded | JobStatus::Failed => Err(JobError::InvalidArgument(format!(
                "cannot start terminal job `{id}`"
            ))),
        }
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, JobTrackerInner>> {
        self.inner
            .lock()
            .map_err(|_| JobError::StateUnavailable("job tracker lock poisoned".to_string()))
    }
}

impl JobTrackerInner {
    fn emit(&mut self, id: &JobId, kind: JobEventKind) -> Result<()> {
        let event = self.new_event(id.clone(), kind);
        let record = self
            .jobs
            .get_mut(id)
            .ok_or_else(|| JobError::InvalidArgument(format!("unknown job `{id}`")))?;
        apply_event(&mut record.snapshot, &event.kind, event.timestamp)?;
        record.events.push(event);
        Ok(())
    }

    fn new_event(&mut self, job_id: JobId, kind: JobEventKind) -> JobEvent {
        self.next_sequence += 1;
        JobEvent {
            job_id,
            sequence: self.next_sequence,
            timestamp: Timestamp::now(),
            kind,
        }
    }
}

fn apply_event(
    snapshot: &mut JobSnapshot,
    kind: &JobEventKind,
    timestamp: Timestamp,
) -> Result<()> {
    match kind {
        JobEventKind::StatusChanged { status, message } => {
            snapshot.status = *status;
            match status {
                JobStatus::Running => {
                    snapshot.started_at.get_or_insert(timestamp);
                }
                JobStatus::Failed => {
                    snapshot.finished_at.get_or_insert(timestamp);
                    snapshot.failure = Some(JobFailure {
                        message: message.clone().unwrap_or_else(|| "job failed".to_string()),
                    });
                }
                JobStatus::Succeeded | JobStatus::Cancelled => {
                    snapshot.finished_at.get_or_insert(timestamp);
                }
                JobStatus::Queued | JobStatus::Cancelling => {}
            }
        }
        JobEventKind::Progress(progress) => {
            progress.validate()?;
            snapshot.progress = Some(progress.clone());
        }
        JobEventKind::Log(entry) => {
            snapshot.logs.push(entry.clone());
        }
        JobEventKind::Artifact(artifact) => {
            artifact.validate()?;
            snapshot.artifacts.push(artifact.clone());
        }
        JobEventKind::Metadata { key, value } => {
            if key.trim().is_empty() {
                return Err(JobError::InvalidArgument(
                    "metadata key must not be empty".to_string(),
                ));
            }
            snapshot.metadata.insert(key.clone(), value.clone());
        }
    }
    Ok(())
}

fn snapshot_matches_filter(snapshot: &JobSnapshot, filter: &JobListFilter) -> bool {
    if filter
        .status
        .is_some_and(|status| snapshot.status != status)
    {
        return false;
    }
    if filter
        .kind
        .as_deref()
        .is_some_and(|kind| snapshot.spec.kind.as_deref() != Some(kind))
    {
        return false;
    }
    filter
        .metadata
        .iter()
        .all(|(key, value)| snapshot.metadata.get(key) == Some(value))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancelling_queued_job_is_terminal_before_start() {
        let tracker = JobTracker::new();
        let job = tracker
            .create(JobSpec::new("queued-cancel", "Queued cancellation").unwrap())
            .unwrap();

        job.request_cancel().unwrap();

        let snapshot = tracker.snapshot(job.id()).unwrap().unwrap();
        assert_eq!(snapshot.status, JobStatus::Cancelled);
        assert!(snapshot.started_at.is_none());
        assert!(snapshot.finished_at.is_some());
        assert_eq!(job.mark_running(), Err(JobError::Cancelled));
        assert_eq!(
            tracker.snapshot(job.id()).unwrap().unwrap().status,
            JobStatus::Cancelled
        );

        let statuses = tracker
            .events(job.id())
            .unwrap()
            .into_iter()
            .filter_map(|event| match event.kind {
                JobEventKind::StatusChanged { status, .. } => Some(status),
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(statuses, vec![JobStatus::Queued, JobStatus::Cancelled]);
    }

    #[test]
    fn tracker_captures_progress_logs_and_artifacts() {
        let tracker = JobTracker::new();
        let spec = JobSpec::new("render-001", "Render preview")
            .unwrap()
            .with_kind("render")
            .unwrap()
            .with_metadata("project", "demo")
            .unwrap();
        let job = tracker.create(spec).unwrap();

        job.mark_running().unwrap();
        let context = job.context();
        context
            .progress(
                JobProgress::new(2, Some(4))
                    .unwrap()
                    .unit("frames")
                    .unwrap()
                    .message("halfway"),
            )
            .unwrap();
        context.info("rendered preview frame").unwrap();
        context
            .artifact(
                JobArtifact::new("preview", "Preview image")
                    .kind("image")
                    .path("out/preview.png")
                    .content_type("image/png"),
            )
            .unwrap();
        context.metadata("priority", "normal").unwrap();
        job.mark_succeeded().unwrap();

        let snapshot = tracker.snapshot(job.id()).unwrap().unwrap();
        assert_eq!(snapshot.status, JobStatus::Succeeded);
        assert_eq!(snapshot.progress.unwrap().percent(), Some(50.0));
        assert_eq!(snapshot.logs.len(), 1);
        assert_eq!(snapshot.artifacts.len(), 1);
        assert_eq!(snapshot.metadata["project"], "demo");
        assert_eq!(snapshot.metadata["priority"], "normal");
        assert!(snapshot.started_at.is_some());
        assert!(snapshot.finished_at.is_some());

        let events = tracker.events(job.id()).unwrap();
        assert!(events.len() >= 6);
        assert!(events
            .windows(2)
            .all(|pair| pair[0].sequence < pair[1].sequence));
    }
}
