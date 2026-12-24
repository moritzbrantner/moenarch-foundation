//! Job status and the serialized records of a finished job.

use runtime_core::{Diagnostic, OperationId};
use serde::{Deserialize, Serialize};

use crate::artifacts::ArtifactRef;
use crate::progress::JobProgress;
use crate::spec::JobId;
use crate::tracker::JobSnapshot;

/// Current lifecycle state for a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    /// The job has been created but has not started.
    Queued,
    /// The job is actively running.
    Running,
    /// Cancellation was requested and worker code should stop soon.
    Cancelling,
    /// The job completed successfully.
    Succeeded,
    /// The job stopped because it failed.
    Failed,
    /// The job stopped after cancellation.
    Cancelled,
}

impl JobStatus {
    /// Returns whether this status is terminal.
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Cancelled)
    }
}

/// A structured failure record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobFailure {
    /// Failure message.
    pub message: String,
}

/// Serializable manifest for a job-scoped operation.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JobManifest {
    /// Stable job identifier.
    pub job_id: JobId,
    /// Runtime operation associated with this job.
    pub operation_id: OperationId,
    /// Current lifecycle status.
    pub status: JobStatus,
    /// Latest progress value.
    pub progress: Option<JobProgress>,
    /// Diagnostics emitted by the operation.
    pub diagnostics: Vec<Diagnostic>,
    /// Artifacts produced by the operation.
    pub artifacts: Vec<ArtifactRef>,
    /// Caller or runtime metadata.
    pub metadata: serde_json::Value,
    /// Creation timestamp for lightweight manifests.
    pub created_at: Option<String>,
    /// Last update timestamp for lightweight manifests.
    pub updated_at: Option<String>,
}

impl JobManifest {
    /// Builds a manifest projection from a tracked job snapshot.
    pub fn from_snapshot(
        operation_id: OperationId,
        snapshot: JobSnapshot,
        artifacts: Vec<ArtifactRef>,
        metadata: serde_json::Value,
    ) -> Self {
        Self {
            job_id: snapshot.spec.id.clone(),
            operation_id,
            status: snapshot.status,
            progress: snapshot.progress,
            diagnostics: Vec::new(),
            artifacts,
            metadata,
            created_at: Some(snapshot.created_at.to_string()),
            updated_at: snapshot
                .finished_at
                .or(snapshot.started_at)
                .map(|timestamp| timestamp.to_string())
                .or_else(|| Some(snapshot.created_at.to_string())),
        }
    }
}

/// Serializable operation result envelope.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OperationResult<T> {
    /// Operation value when one was produced.
    pub value: Option<T>,
    /// Diagnostics emitted during execution.
    pub diagnostics: Vec<Diagnostic>,
    /// Artifacts produced during execution.
    pub artifacts: Vec<ArtifactRef>,
}

impl<T> OperationResult<T> {
    /// Creates a result with a value and no diagnostics or artifacts.
    pub fn value(value: T) -> Self {
        Self {
            value: Some(value),
            diagnostics: Vec::new(),
            artifacts: Vec::new(),
        }
    }

    /// Creates an empty result envelope.
    pub fn empty() -> Self {
        Self {
            value: None,
            diagnostics: Vec::new(),
            artifacts: Vec::new(),
        }
    }
}

/// Serializable job result envelope.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct JobResult<T> {
    /// Stable job identifier.
    pub job_id: JobId,
    /// Terminal or current job status.
    pub status: JobStatus,
    /// Operation result payload.
    pub result: OperationResult<T>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn operation_result_serializes_contract_fields() {
        let result = OperationResult::value(42_u32);
        let json = serde_json::to_string(&result).expect("serialize result");

        assert!(json.contains("\"value\":42"));
        assert!(json.contains("\"diagnostics\":[]"));
        assert!(json.contains("\"artifacts\":[]"));
    }

    #[test]
    fn job_manifest_uses_camel_case_json() {
        let manifest = JobManifest {
            job_id: JobId::new("job-1").unwrap(),
            operation_id: OperationId::new("describe"),
            status: JobStatus::Succeeded,
            progress: Some(JobProgress::new(1, Some(1)).unwrap()),
            diagnostics: Vec::new(),
            artifacts: Vec::new(),
            metadata: serde_json::json!({"kind": "test"}),
            created_at: Some("unix:1".to_string()),
            updated_at: Some("unix:2".to_string()),
        };

        let json = serde_json::to_string(&manifest).expect("serialize manifest");

        assert!(json.contains("\"jobId\":\"job-1\""));
        assert!(json.contains("\"operationId\":\"describe\""));
        assert!(json.contains("\"status\":\"succeeded\""));
        assert!(json.contains("\"createdAt\":\"unix:1\""));
    }
}
