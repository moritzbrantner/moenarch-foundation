//! Running a job on a background thread with a tracked context.

use std::thread;
use std::thread::JoinHandle;

use crate::error::{JobError, Result};
use crate::handle::{JobContext, JobHandle};
use crate::spec::{JobId, JobSpec};
use crate::tracker::JobTracker;

/// Std-thread backed runner for simple background execution.
#[derive(Debug, Clone, Default)]
pub struct BackgroundJobRunner {
    tracker: JobTracker,
}

impl BackgroundJobRunner {
    /// Creates a runner using the supplied tracker.
    pub fn new(tracker: JobTracker) -> Self {
        Self { tracker }
    }

    /// Returns the backing tracker.
    pub fn tracker(&self) -> JobTracker {
        self.tracker.clone()
    }

    /// Creates a job and runs it on a new thread.
    pub fn spawn<F>(&self, spec: JobSpec, run: F) -> Result<JobJoinHandle>
    where
        F: FnOnce(JobContext) -> Result<()> + Send + 'static,
    {
        let job = self.tracker.create(spec)?;
        let thread_job = job.clone();
        let join = thread::spawn(move || {
            thread_job.mark_running()?;
            let context = thread_job.context();
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(context)));
            match result {
                Ok(Ok(())) => {
                    thread_job.mark_succeeded()?;
                    Ok(())
                }
                Ok(Err(JobError::Cancelled)) => {
                    let _ = thread_job.mark_cancelled(Some("cancelled".to_string()));
                    Err(JobError::Cancelled)
                }
                Ok(Err(error)) => {
                    let _ = thread_job.mark_failed(error.failure_message());
                    Err(error)
                }
                Err(_) => {
                    let message = "job panicked".to_string();
                    let _ = thread_job.mark_failed(message.clone());
                    Err(JobError::Failed(message))
                }
            }
        });

        Ok(JobJoinHandle {
            job,
            join: Some(join),
        })
    }
}

/// Join handle returned by `BackgroundJobRunner`.
#[derive(Debug)]
pub struct JobJoinHandle {
    job: JobHandle,
    join: Option<JoinHandle<Result<()>>>,
}

impl JobJoinHandle {
    /// Returns the job id.
    pub fn id(&self) -> &JobId {
        self.job.id()
    }

    /// Returns the tracked job handle.
    pub fn job(&self) -> &JobHandle {
        &self.job
    }

    /// Requests cancellation.
    pub fn request_cancel(&self) -> Result<()> {
        self.job.request_cancel()
    }

    /// Waits for the worker thread to finish.
    pub fn join(&mut self) -> Result<()> {
        let join = self
            .join
            .take()
            .ok_or_else(|| JobError::InvalidArgument("job already joined".to_string()))?;
        join.join()
            .map_err(|_| JobError::Failed("job thread panicked".to_string()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::JobStatus;
    use std::sync::{Arc, Barrier};

    #[test]
    fn runner_records_failures() {
        let runner = BackgroundJobRunner::default();
        let mut handle = runner
            .spawn(JobSpec::new("fail-001", "Fail").unwrap(), |_context| {
                Err(JobError::Failed("boom".to_string()))
            })
            .unwrap();

        assert_eq!(handle.join(), Err(JobError::Failed("boom".to_string())));
        let snapshot = runner.tracker().snapshot(handle.id()).unwrap().unwrap();
        assert_eq!(snapshot.status, JobStatus::Failed);
        assert_eq!(snapshot.failure.unwrap().message, "boom");
    }

    #[test]
    fn runner_supports_cooperative_cancellation() {
        let runner = BackgroundJobRunner::default();
        let entered_worker = Arc::new(Barrier::new(2));
        let release_worker = Arc::new(Barrier::new(2));
        let worker_entered = entered_worker.clone();
        let worker_release = release_worker.clone();
        let mut handle = runner
            .spawn(
                JobSpec::new("cancel-001", "Cancel").unwrap(),
                move |context| {
                    worker_entered.wait();
                    worker_release.wait();
                    context.check_cancelled()
                },
            )
            .unwrap();

        entered_worker.wait();
        handle.request_cancel().unwrap();
        assert_eq!(
            runner
                .tracker()
                .snapshot(handle.id())
                .unwrap()
                .unwrap()
                .status,
            JobStatus::Cancelling
        );
        release_worker.wait();
        assert_eq!(handle.join(), Err(JobError::Cancelled));
        let snapshot = runner.tracker().snapshot(handle.id()).unwrap().unwrap();
        assert_eq!(snapshot.status, JobStatus::Cancelled);
    }
}
