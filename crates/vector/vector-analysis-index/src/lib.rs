#![doc = include_str!("../README.md")]

pub mod approximate;
mod error;
#[cfg(feature = "hnsw")]
pub mod hnsw;
mod record;
mod search;
pub mod surface;
#[cfg(feature = "work-counters")]
pub mod work;
#[cfg(not(feature = "work-counters"))]
mod work;

pub use record::{SerializableVectorRecord, VectorRecord, VectorRecordId, VectorRecordMetadata};
pub use search::{
    assign_nearest_centroids, SearchConfig, SearchResult, VectorHit, VectorSearchFilter,
    VectorSearchIndex,
};
