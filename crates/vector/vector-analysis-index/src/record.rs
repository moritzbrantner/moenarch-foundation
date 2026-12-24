//! Vector records, their identity, metadata, and serialized form.

use std::collections::BTreeMap;
use std::fmt;

use serde::{Deserialize, Serialize};
use vector_analysis_core::DenseVector;

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
/// Data type for vector record identifier.
pub struct VectorRecordId(String);

impl VectorRecordId {
    /// Creates a new value.
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    /// Borrows this value as a str.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Consumes this value into a string.
    pub fn into_string(self) -> String {
        self.0
    }
}

impl fmt::Display for VectorRecordId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl AsRef<str> for VectorRecordId {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl From<String> for VectorRecordId {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for VectorRecordId {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
/// Data type for vector record metadata.
pub struct VectorRecordMetadata {
    /// The tags value.
    pub tags: Vec<String>,
    /// Metadata associated with this value.
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq)]
/// Data type for vector record.
pub struct VectorRecord {
    /// Identifier for this value.
    pub id: String,
    /// The vector value.
    pub vector: DenseVector,
    /// The payload value.
    pub payload: VectorRecordMetadata,
}

impl VectorRecord {
    /// Creates a new value.
    pub fn new(id: impl Into<VectorRecordId>, vector: DenseVector) -> Self {
        Self::with_payload(id, vector, VectorRecordMetadata::default())
    }

    /// Returns this value with payload.
    pub fn with_payload(
        id: impl Into<VectorRecordId>,
        vector: DenseVector,
        payload: VectorRecordMetadata,
    ) -> Self {
        let id = id.into();
        Self {
            id: id.into_string(),
            vector,
            payload,
        }
    }

    /// Returns record identifier.
    pub fn record_id(&self) -> VectorRecordId {
        VectorRecordId::from(self.id.clone())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
/// Data type for serializable vector record.
pub struct SerializableVectorRecord {
    /// Identifier for this value.
    pub id: VectorRecordId,
    /// The vector value.
    pub vector: Vec<f32>,
    /// The payload value.
    pub payload: VectorRecordMetadata,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::search::VectorSearchIndex;

    #[test]
    fn export_records_round_trip() {
        let mut index = VectorSearchIndex::new();
        index
            .add(VectorRecord::with_payload(
                "alpha",
                DenseVector::new([1.0, 0.0]).unwrap(),
                VectorRecordMetadata {
                    tags: vec!["docs".to_string()],
                    metadata: BTreeMap::from([(String::from("lang"), String::from("en"))]),
                },
            ))
            .unwrap();

        let exported = index.export_records();
        let imported = VectorSearchIndex::import_records(exported).unwrap();

        assert_eq!(imported.records(), index.records());
    }
}
