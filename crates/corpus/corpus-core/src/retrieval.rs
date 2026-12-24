//! Retrieval queries, hits, and the retriever contract.

use std::error::Error;

use serde::{Deserialize, Serialize};

use crate::error::{ContractResult, CorpusContractError};
use crate::id::SegmentId;
use crate::record::{CorpusItemRef, Metadata};

/// Broad retrieval strategies that multiple search backends can implement.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetrievalStrategy {
    /// Lexical/full-text retrieval.
    Lexical,
    /// Semantic/vector retrieval.
    Semantic,
    /// Combined lexical and semantic retrieval.
    Hybrid,
    /// Media/content similarity retrieval.
    Similarity,
    /// Exact identifier/hash/value matching.
    Exact,
    /// A named strategy not yet standardized by this crate.
    Other(String),
}

/// Portable retrieval query input.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "input_type", content = "value", rename_all = "snake_case")]
pub enum RetrievalInput {
    /// Textual query supplied by the caller.
    Text(String),
    /// Existing corpus item used as the query object.
    Item(CorpusItemRef),
    /// Dense numeric query representation supplied by an analysis/embedding layer.
    DenseVector(Vec<f32>),
}

/// Backend-neutral retrieval request.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetrievalQuery {
    /// Query material.
    pub input: RetrievalInput,
    /// Requested retrieval strategy.
    pub strategy: RetrievalStrategy,
    /// Maximum number of hits to return.
    pub limit: usize,
    /// Simple deterministic metadata equality filters.
    #[serde(default)]
    pub filters: Metadata,
}

impl RetrievalQuery {
    /// Creates a validated retrieval query.
    pub fn new(
        input: RetrievalInput,
        strategy: RetrievalStrategy,
        limit: usize,
    ) -> ContractResult<Self> {
        if limit == 0 {
            return Err(CorpusContractError::InvalidQuery(
                "result limit must be greater than zero",
            ));
        }
        match &input {
            RetrievalInput::Text(text) if text.trim().is_empty() => {
                return Err(CorpusContractError::InvalidQuery(
                    "text input must not be empty",
                ));
            }
            RetrievalInput::DenseVector(values) if values.is_empty() => {
                return Err(CorpusContractError::InvalidQuery(
                    "dense vector input must not be empty",
                ));
            }
            RetrievalInput::DenseVector(values) => {
                if let Some(index) = values.iter().position(|value| !value.is_finite()) {
                    return Err(CorpusContractError::InvalidVectorValue { index });
                }
            }
            RetrievalInput::Text(_) | RetrievalInput::Item(_) => {}
        }
        Ok(Self {
            input,
            strategy,
            limit,
            filters: Metadata::new(),
        })
    }
}

/// One ranked retrieval result.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RetrievalHit {
    /// Matched corpus record.
    pub item: CorpusItemRef,
    /// Zero-based portable ordering position assigned by the retriever.
    pub rank: usize,
    /// Optional backend-defined score. Its scale is not portable across retrievers.
    pub raw_score: Option<f32>,
    /// Segments that explain or localize the match when available.
    #[serde(default)]
    pub matched_segments: Vec<SegmentId>,
    /// Deterministic hit metadata such as backend-specific score components.
    #[serde(default)]
    pub metadata: Metadata,
}

impl RetrievalHit {
    /// Creates an unscored ranked hit.
    #[must_use]
    pub fn new(item: CorpusItemRef, rank: usize) -> Self {
        Self {
            item,
            rank,
            raw_score: None,
            matched_segments: Vec::new(),
            metadata: Metadata::new(),
        }
    }
}

/// Minimal search seam over one or more corpus indexes.
pub trait Retriever {
    /// Backend-specific error type.
    type Error: Error + Send + Sync + 'static;

    /// Returns hits in the retriever's canonical ranked order.
    fn retrieve(
        &self,
        query: &RetrievalQuery,
    ) -> std::result::Result<Vec<RetrievalHit>, Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::id::AssetId;
    use crate::test_support::FixtureError;

    struct FixtureRetriever;

    impl Retriever for FixtureRetriever {
        type Error = FixtureError;

        fn retrieve(
            &self,
            query: &RetrievalQuery,
        ) -> std::result::Result<Vec<RetrievalHit>, Self::Error> {
            Ok(vec![RetrievalHit::new(
                CorpusItemRef::Asset(AssetId::derive(&["fixture", &query.limit.to_string()])),
                0,
            )])
        }
    }

    #[test]
    fn retrieval_contract_validates_inputs_and_preserves_rank() {
        let query = RetrievalQuery::new(
            RetrievalInput::Text("rust corpus".into()),
            RetrievalStrategy::Hybrid,
            10,
        )
        .unwrap();
        let hits = FixtureRetriever.retrieve(&query).unwrap();
        assert_eq!(hits[0].rank, 0);

        assert!(RetrievalQuery::new(
            RetrievalInput::Text("  ".into()),
            RetrievalStrategy::Lexical,
            10,
        )
        .is_err());
        assert!(RetrievalQuery::new(
            RetrievalInput::DenseVector(vec![0.0, f32::NAN]),
            RetrievalStrategy::Semantic,
            10,
        )
        .is_err());
        assert!(RetrievalQuery::new(
            RetrievalInput::Text("x".into()),
            RetrievalStrategy::Exact,
            0,
        )
        .is_err());
    }
}
