#![doc = include_str!("../README.md")]

mod error;
mod id;
mod record;
mod retrieval;
#[cfg(test)]
mod test_support;

pub use error::{ContractResult, CorpusContractError};
pub use id::{AssetId, ContentHash, RepresentationId, SegmentId, SourceId};
pub use record::{
    Asset, AssetKind, ContentRef, CorpusItemRef, CorpusRecord, CorpusStore, Metadata, Provenance,
    Representation, RepresentationKind, Segment, SegmentLocator, Source, SourceKind, Span,
};
pub use retrieval::{RetrievalHit, RetrievalInput, RetrievalQuery, RetrievalStrategy, Retriever};
