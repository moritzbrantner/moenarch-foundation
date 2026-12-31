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
    /// Log entries of the job, oldest first.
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
    /// The job's state without its log entries. Those are kept once, in
    /// `events`, and [`JobRecord::snapshot`] puts the two together.
    state: JobSnapshot,
    events: Vec<JobEvent>,
    /// Sequence number of the event that finished the job.
    finished_sequence: Option<u64>,
}

impl JobRecord {
    fn snapshot(&self) -> JobSnapshot {
        let mut snapshot = self.state.clone();
        snapshot.logs = self
            .events
            .iter()
            .filter_map(|event| match &event.kind {
                JobEventKind::Log(entry) => Some(entry.clone()),
                _ => None,
            })
            .collect();
        snapshot
    }
}

#[derive(Debug, Default)]
struct JobTrackerInner {
    jobs: BTreeMap<JobId, JobRecord>,
    next_sequence: u64,
    finished_job_limit: Option<usize>,
}

/// In-memory tracker for job snapshots and event history.
///
/// A tracker keeps every job, with its events and log entries, until the job
/// is removed. A service that runs one tracker for a long time should call
/// [`JobTracker::remove`] for the jobs it no longer needs, or create the
/// tracker with [`JobTracker::with_finished_job_limit`].
#[derive(Debug, Clone, Default)]
pub struct JobTracker {
    inner: Arc<Mutex<JobTrackerInner>>,
}

impl JobTracker {
    /// Creates an empty tracker that keeps finished jobs until
    /// [`JobTracker::remove`] is called for them.
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an empty tracker that keeps at most `limit` finished jobs.
    ///
    /// Whenever a job finishes and more than `limit` finished jobs are
    /// tracked, the ones that finished first are removed, as
    /// [`JobTracker::remove`] would. A job that has not finished is never
    /// removed and does not count towards the limit. With a limit of zero a
    /// job is removed as soon as it finishes.
    pub fn with_finished_job_limit(limit: usize) -> Self {
        Self {
            inner: Arc::new(Mutex::new(JobTrackerInner {
                finished_job_limit: Some(limit),
                ..JobTrackerInner::default()
            })),
        }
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
                state: snapshot,
                events: vec![event],
                finished_sequence: None,
            },
        );

        Ok(JobHandle {
            id: spec.id,
            token,
            tracker: self.clone(),
        })
    }

    /// Stops tracking a finished job and returns its last snapshot.
    ///
    /// Returns `None` when no job with this id is tracked. A job that has not
    /// finished is refused with [`JobError::InvalidArgument`] and stays
    /// tracked. After the removal the job's events are gone, its handles and
    /// contexts report an unknown job, and its id may be used for a new job.
    pub fn remove(&self, id: &JobId) -> Result<Option<JobSnapshot>> {
        let mut inner = self.lock()?;
        match inner.jobs.get(id) {
            None => Ok(None),
            Some(record) if record.finished_sequence.is_none() => Err(JobError::InvalidArgument(
                format!("job `{id}` has not finished"),
            )),
            Some(_) => Ok(inner.jobs.remove(id).map(|record| record.snapshot())),
        }
    }

    /// Returns a snapshot for a job.
    pub fn snapshot(&self, id: &JobId) -> Result<Option<JobSnapshot>> {
        Ok(self.lock()?.jobs.get(id).map(JobRecord::snapshot))
    }

    /// Lists all tracked job snapshots.
    pub fn snapshots(&self) -> Result<Vec<JobSnapshot>> {
        Ok(self
            .lock()?
            .jobs
            .values()
            .map(JobRecord::snapshot)
            .collect())
    }

    /// Lists snapshots matching a status, kind, and metadata filter.
    pub fn query_snapshots(&self, filter: JobListFilter) -> Result<Vec<JobSnapshot>> {
        Ok(self
            .lock()?
            .jobs
            .values()
            .filter(|record| snapshot_matches_filter(&record.state, &filter))
            .map(JobRecord::snapshot)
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
            .state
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
            .state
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
        apply_event(&mut record.state, &event.kind, event.timestamp)?;
        let finished_now = record.finished_sequence.is_none() && record.state.status.is_terminal();
        if finished_now {
            record.finished_sequence = Some(event.sequence);
        }
        record.events.push(event);
        if finished_now {
            self.drop_oldest_finished();
        }
        Ok(())
    }

    /// Removes the jobs that finished first until at most
    /// `finished_job_limit` finished jobs are left.
    fn drop_oldest_finished(&mut self) {
        let Some(limit) = self.finished_job_limit else {
            return;
        };
        let mut finished: Vec<(u64, &JobId)> = self
            .jobs
            .iter()
            .filter_map(|(id, record)| Some((record.finished_sequence?, id)))
            .collect();
        let excess = finished.len().saturating_sub(limit);
        if excess == 0 {
            return;
        }
        finished.sort_unstable_by_key(|(sequence, _)| *sequence);
        let oldest: Vec<JobId> = finished[..excess]
            .iter()
            .map(|(_, id)| (*id).clone())
            .collect();
        for id in oldest {
            self.jobs.remove(&id);
        }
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
        // A log entry is stored with its event only; `JobRecord::snapshot`
        // reads it from there.
        JobEventKind::Log(_) => {}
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

    fn create(tracker: &JobTracker, id: &str) -> JobHandle {
        tracker.create(JobSpec::new(id, id).unwrap()).unwrap()
    }

    fn finish(tracker: &JobTracker, id: &str) -> JobHandle {
        let job = create(tracker, id);
        job.mark_running().unwrap();
        job.mark_succeeded().unwrap();
        job
    }

    fn tracked_ids(tracker: &JobTracker) -> Vec<String> {
        tracker
            .snapshots()
            .unwrap()
            .into_iter()
            .map(|snapshot| snapshot.spec.id.as_str().to_string())
            .collect()
    }

    #[test]
    fn snapshot_logs_are_the_log_events_in_order() {
        let tracker = JobTracker::new();
        let job = create(&tracker, "logs");
        job.mark_running().unwrap();
        let context = job.context();
        context.info("first").unwrap();
        context
            .progress(JobProgress::new(1, Some(2)).unwrap())
            .unwrap();
        context.warn("second").unwrap();

        let logged = tracker
            .events(job.id())
            .unwrap()
            .into_iter()
            .filter_map(|event| match event.kind {
                JobEventKind::Log(entry) => Some(entry),
                _ => None,
            })
            .collect::<Vec<_>>();
        let messages = logged
            .iter()
            .map(|entry| entry.message.as_str())
            .collect::<Vec<_>>();
        assert_eq!(messages, ["first", "second"]);
        assert_eq!(tracker.snapshot(job.id()).unwrap().unwrap().logs, logged);
        assert_eq!(tracker.snapshots().unwrap()[0].logs, logged);
        assert_eq!(
            tracker.query_snapshots(JobListFilter::default()).unwrap()[0].logs,
            logged
        );
    }

    #[test]
    fn remove_forgets_a_finished_job() {
        let tracker = JobTracker::new();
        let job = finish(&tracker, "done");
        job.context().info("after the end").unwrap();
        let kept = finish(&tracker, "kept");

        let removed = tracker.remove(job.id()).unwrap().unwrap();
        assert_eq!(removed.status, JobStatus::Succeeded);
        assert_eq!(removed.logs.len(), 1);

        assert_eq!(tracker.snapshot(job.id()).unwrap(), None);
        assert!(tracker.events(job.id()).unwrap().is_empty());
        assert_eq!(tracked_ids(&tracker), ["kept"]);
        assert_eq!(tracker.remove(job.id()).unwrap(), None);
        assert!(matches!(
            job.context().info("too late"),
            Err(JobError::InvalidArgument(_))
        ));
        assert!(tracker.snapshot(kept.id()).unwrap().is_some());

        // The id is free again.
        create(&tracker, "done");
    }

    #[test]
    fn remove_accepts_every_terminal_status() {
        let tracker = JobTracker::new();
        let failed = create(&tracker, "failed");
        failed.mark_running().unwrap();
        failed.mark_failed("broken").unwrap();
        let cancelled = create(&tracker, "cancelled");
        cancelled.request_cancel().unwrap();

        assert_eq!(
            tracker.remove(failed.id()).unwrap().unwrap().status,
            JobStatus::Failed
        );
        assert_eq!(
            tracker.remove(cancelled.id()).unwrap().unwrap().status,
            JobStatus::Cancelled
        );
        assert!(tracked_ids(&tracker).is_empty());
    }

    #[test]
    fn remove_refuses_a_job_that_has_not_finished() {
        let tracker = JobTracker::new();
        let job = create(&tracker, "busy");
        let assert_refused = |status: JobStatus| {
            assert_eq!(
                tracker.remove(job.id()),
                Err(JobError::InvalidArgument(
                    "job `busy` has not finished".to_string()
                ))
            );
            assert_eq!(tracker.snapshot(job.id()).unwrap().unwrap().status, status);
        };

        assert_refused(JobStatus::Queued);
        job.mark_running().unwrap();
        assert_refused(JobStatus::Running);
        job.request_cancel().unwrap();
        assert_refused(JobStatus::Cancelling);

        job.mark_cancelled(None).unwrap();
        assert!(tracker.remove(job.id()).unwrap().is_some());
    }

    #[test]
    fn finished_job_limit_drops_the_jobs_that_finished_first() {
        let tracker = JobTracker::with_finished_job_limit(2);
        // Created first and finished last: the order of finishing decides,
        // not the order of creation or of the ids.
        let slow = create(&tracker, "a-slow");
        slow.mark_running().unwrap();
        let queued = create(&tracker, "b-queued");

        let first = finish(&tracker, "z-first");
        finish(&tracker, "y-second");
        assert_eq!(
            tracked_ids(&tracker),
            ["a-slow", "b-queued", "y-second", "z-first"]
        );

        // Reporting on a finished job again does not make it newer.
        first.mark_failed("reported twice").unwrap();
        finish(&tracker, "x-third");
        assert_eq!(
            tracked_ids(&tracker),
            ["a-slow", "b-queued", "x-third", "y-second"]
        );

        slow.mark_succeeded().unwrap();
        assert_eq!(tracked_ids(&tracker), ["a-slow", "b-queued", "x-third"]);

        // Many more jobs finish; the queued one is never dropped.
        for index in 0..20 {
            finish(&tracker, &format!("more-{index:02}"));
        }
        assert_eq!(tracked_ids(&tracker), ["b-queued", "more-18", "more-19"]);
        assert_eq!(
            tracker.snapshot(queued.id()).unwrap().unwrap().status,
            JobStatus::Queued
        );
    }

    #[test]
    fn finished_job_limit_never_drops_a_running_job() {
        let tracker = JobTracker::with_finished_job_limit(0);
        let running = create(&tracker, "running");
        running.mark_running().unwrap();
        let cancelling = create(&tracker, "cancelling");
        cancelling.mark_running().unwrap();
        cancelling.request_cancel().unwrap();
        create(&tracker, "queued");

        finish(&tracker, "done");

        assert_eq!(tracked_ids(&tracker), ["cancelling", "queued", "running"]);

        // With a limit of zero a job goes as soon as it finishes.
        running.mark_failed("broken").unwrap();
        assert_eq!(tracked_ids(&tracker), ["cancelling", "queued"]);
    }

    #[test]
    fn finished_jobs_are_kept_without_a_limit() {
        for tracker in [JobTracker::new(), JobTracker::default()] {
            for index in 0..200 {
                finish(&tracker, &format!("job-{index:03}"));
            }
            assert_eq!(tracker.snapshots().unwrap().len(), 200);
        }
    }
}
