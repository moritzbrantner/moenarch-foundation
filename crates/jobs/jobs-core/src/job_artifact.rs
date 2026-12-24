//! Artifacts a job reports.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::artifacts::{ArtifactKind, ArtifactRef};
use crate::error::{JobError, Result};
use crate::metadata::insert_metadata;

/// Artifact produced by a job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JobArtifact {
    /// Stable artifact identifier within the job.
    pub id: String,
    /// Human-readable artifact name.
    pub name: String,
    /// Optional artifact kind, for example `image`, `report`, or `log`.
    pub kind: Option<String>,
    /// Optional local filesystem path.
    pub path: Option<PathBuf>,
    /// Optional URI for remote artifacts.
    pub uri: Option<String>,
    /// Optional media type.
    pub content_type: Option<String>,
    /// Optional byte size.
    pub bytes: Option<u64>,
    /// Caller-defined metadata.
    pub metadata: BTreeMap<String, String>,
}

impl JobArtifact {
    /// Creates a new artifact.
    pub fn new(id: impl Into<String>, name: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind: None,
            path: None,
            uri: None,
            content_type: None,
            bytes: None,
            metadata: BTreeMap::new(),
        }
    }

    /// Creates a lightweight job artifact from a generic artifact reference.
    pub fn from_artifact_ref(reference: &ArtifactRef) -> Self {
        let mut artifact = Self::new(reference.id.as_str(), reference.id.as_str())
            .kind(artifact_kind_name(&reference.kind))
            .uri(reference.uri.clone())
            .content_type(reference.media_type.clone());
        artifact.bytes = reference.size_bytes;
        artifact.metadata = reference.metadata.clone();
        artifact
    }

    /// Sets the artifact kind.
    pub fn kind(mut self, kind: impl Into<String>) -> Self {
        self.kind = Some(kind.into());
        self
    }

    /// Sets the local path.
    pub fn path(mut self, path: impl AsRef<Path>) -> Self {
        self.path = Some(path.as_ref().to_path_buf());
        self
    }

    /// Sets the remote URI.
    pub fn uri(mut self, uri: impl Into<String>) -> Self {
        self.uri = Some(uri.into());
        self
    }

    /// Sets the content type.
    pub fn content_type(mut self, content_type: impl Into<String>) -> Self {
        self.content_type = Some(content_type.into());
        self
    }

    /// Sets the byte size.
    pub fn bytes(mut self, bytes: u64) -> Self {
        self.bytes = Some(bytes);
        self
    }

    /// Adds caller-defined metadata.
    pub fn metadata(mut self, key: impl Into<String>, value: impl Into<String>) -> Result<Self> {
        insert_metadata(&mut self.metadata, key, value)?;
        Ok(self)
    }

    /// Validates this value.
    pub fn validate(&self) -> Result<()> {
        if self.id.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "artifact id must not be empty".to_string(),
            ));
        }
        if self.name.trim().is_empty() {
            return Err(JobError::InvalidArgument(
                "artifact name must not be empty".to_string(),
            ));
        }
        Ok(())
    }
}

fn artifact_kind_name(kind: &ArtifactKind) -> String {
    match kind {
        ArtifactKind::File => "file",
        ArtifactKind::Directory => "directory",
        ArtifactKind::Image => "image",
        ArtifactKind::Audio => "audio",
        ArtifactKind::Video => "video",
        ArtifactKind::Text => "text",
        ArtifactKind::Json => "json",
        ArtifactKind::Log => "log",
        ArtifactKind::Archive => "archive",
        ArtifactKind::Binary => "binary",
        ArtifactKind::Other(value) => value.as_str(),
    }
    .to_string()
}
