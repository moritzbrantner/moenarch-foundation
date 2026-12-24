#![doc = include_str!("../README.md")]

pub mod artifacts;
mod cancellation;
mod error;
mod event;
mod handle;
mod job_artifact;
mod log;
mod manifest;
mod metadata;
mod progress;
mod runner;
mod spec;
pub mod surface;
mod tracker;

pub use artifacts::*;
pub use cancellation::CancellationToken;
pub use error::{JobError, Result};
pub use event::{JobEvent, JobEventFilter, JobEventKind};
pub use handle::{JobContext, JobHandle};
pub use job_artifact::JobArtifact;
pub use log::{JobLogEntry, JobLogLevel};
pub use manifest::{JobFailure, JobManifest, JobResult, JobStatus, OperationResult};
pub use progress::JobProgress;
pub use runner::{BackgroundJobRunner, JobJoinHandle};
pub use runtime_core::ArtifactId;
pub use spec::{JobId, JobSpec};
pub use tracker::{JobListFilter, JobSnapshot, JobTracker};
