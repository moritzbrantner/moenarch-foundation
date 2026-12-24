//! Corpus records, their provenance, and the store that holds them.

use std::collections::BTreeMap;
use std::error::Error;

use serde::{Deserialize, Serialize};

use crate::error::{ContractResult, CorpusContractError};
use crate::id::{AssetId, ContentHash, RepresentationId, SegmentId, SourceId};

/// Deterministic string metadata used for portable corpus annotations and filters.
pub type Metadata = BTreeMap<String, String>;

/// Half-open coordinate range `[start, end)` used by segment locators.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    /// Inclusive start coordinate.
    pub start: u64,
    /// Exclusive end coordinate.
    pub end: u64,
}

impl Span {
    /// Creates a validated half-open span.
    pub fn new(start: u64, end: u64) -> ContractResult<Self> {
        if end < start {
            return Err(CorpusContractError::InvalidRange { start, end });
        }
        Ok(Self { start, end })
    }

    /// Returns the span length.
    #[must_use]
    pub const fn len(self) -> u64 {
        self.end - self.start
    }

    /// Returns whether the span is empty.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.start == self.end
    }
}

/// Broad source families without binding consumers to one ingestion implementation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceKind {
    /// Files or directories on a filesystem.
    FileSystem,
    /// A network URL or URL-addressed feed.
    Url,
    /// S3-compatible or another object store.
    ObjectStore,
    /// A database-backed source.
    Database,
    /// Material supplied directly by a caller.
    Inline,
    /// A named source family not yet standardized by this crate.
    Other(String),
}

/// Broad asset families used across text and media corpora.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AssetKind {
    /// Plain or structured textual material.
    Text,
    /// A paged or otherwise document-oriented asset.
    Document,
    /// A still or animated image asset.
    Image,
    /// A video asset.
    Video,
    /// An audio asset.
    Audio,
    /// A subtitle or timed-text asset.
    Subtitle,
    /// A web page captured as one corpus asset.
    WebPage,
    /// A named asset family not yet standardized by this crate.
    Other(String),
}

/// A location plus immutable identity metadata for content bytes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentRef {
    /// Consumer-resolvable URI, path, object key, or other location string.
    pub uri: String,
    /// Exact content identity when bytes are available.
    pub hash: Option<ContentHash>,
    /// Optional MIME media type.
    pub media_type: Option<String>,
    /// Optional exact byte length.
    pub byte_length: Option<u64>,
}

/// Origin from which one or more corpus assets are discovered or imported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
    /// Stable source identity.
    pub id: SourceId,
    /// Broad source family.
    pub kind: SourceKind,
    /// Source URI, path, connection label, or another consumer-resolvable locator.
    pub uri: String,
    /// Deterministic source metadata.
    #[serde(default)]
    pub metadata: Metadata,
}

/// One concrete original item in a corpus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Asset {
    /// Stable asset identity.
    pub id: AssetId,
    /// Source from which this asset originates.
    pub source_id: SourceId,
    /// Broad asset family.
    pub kind: AssetKind,
    /// Location and content identity of the original asset bytes.
    pub content: ContentRef,
    /// Deterministic asset metadata.
    #[serde(default)]
    pub metadata: Metadata,
}

/// Portable coordinates for a part of an asset.
///
/// Multiple coordinates may be present together, for example a PDF page plus a
/// character range or a video time range plus frame range. `selectors` is the
/// escape hatch for domain coordinates that have not earned a shared typed field.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct SegmentLocator {
    /// Optional byte coordinates in the original asset.
    pub byte_range: Option<Span>,
    /// Optional character coordinates in extracted text.
    pub character_range: Option<Span>,
    /// Optional zero-based page index.
    pub page_index: Option<u32>,
    /// Optional millisecond coordinates in timed media.
    pub time_range_ms: Option<Span>,
    /// Optional frame coordinates in video.
    pub frame_range: Option<Span>,
    /// Extensible deterministic selectors such as a named section or spatial region.
    #[serde(default)]
    pub selectors: Metadata,
}

/// Reference to any addressable record in a corpus.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(tag = "record_type", content = "id", rename_all = "snake_case")]
pub enum CorpusItemRef {
    /// A source record.
    Source(SourceId),
    /// An asset record.
    Asset(AssetId),
    /// A segment record.
    Segment(SegmentId),
    /// A representation record.
    Representation(RepresentationId),
}

/// Reproducibility metadata for a derived corpus record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// Stable operation name such as `transcribe`, `ocr`, or `chunk`.
    pub operation: String,
    /// Tool, model, library, or algorithm that produced the record.
    pub producer: String,
    /// Optional exact producer/model version.
    pub producer_version: Option<String>,
    /// Records used as direct inputs to this derivation.
    #[serde(default)]
    pub inputs: Vec<CorpusItemRef>,
    /// Optional hash of canonicalized processing parameters.
    pub parameters_hash: Option<ContentHash>,
}

/// Addressable part of an asset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Segment {
    /// Stable segment identity.
    pub id: SegmentId,
    /// Asset that owns this segment.
    pub asset_id: AssetId,
    /// Coordinates mapping the segment back to its asset.
    pub locator: SegmentLocator,
    /// Optional derivation metadata for generated segment boundaries.
    pub provenance: Option<Provenance>,
    /// Deterministic segment metadata.
    #[serde(default)]
    pub metadata: Metadata,
}

/// Common derived representation families.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RepresentationKind {
    /// Extracted or normalized textual content.
    ExtractedText,
    /// Text produced by optical character recognition.
    OcrText,
    /// Speech transcription or timed transcript data.
    Transcript,
    /// A derived thumbnail or preview image.
    Thumbnail,
    /// A dense or sparse embedding payload.
    Embedding,
    /// A perceptual/content similarity hash.
    PerceptualHash,
    /// A metadata projection or normalized metadata document.
    Metadata,
    /// A named representation family not yet standardized by this crate.
    Other(String),
}

/// Derived, rebuildable material attached to a source, asset, segment, or representation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Representation {
    /// Stable representation identity.
    pub id: RepresentationId,
    /// Record this representation describes or derives from.
    pub owner: CorpusItemRef,
    /// Representation family.
    pub kind: RepresentationKind,
    /// Exact identity of the representation payload.
    pub content_hash: ContentHash,
    /// Optional external location for the representation payload.
    pub content: Option<ContentRef>,
    /// Derivation metadata required to understand or rebuild the representation.
    pub provenance: Provenance,
    /// Deterministic representation metadata.
    #[serde(default)]
    pub metadata: Metadata,
}

/// Any persistable corpus record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "record_type", content = "record", rename_all = "snake_case")]
pub enum CorpusRecord {
    /// Source record.
    Source(Source),
    /// Asset record.
    Asset(Asset),
    /// Segment record.
    Segment(Segment),
    /// Derived representation record.
    Representation(Representation),
}

impl CorpusRecord {
    /// Returns the typed reference for this record.
    #[must_use]
    pub fn item_ref(&self) -> CorpusItemRef {
        match self {
            Self::Source(source) => CorpusItemRef::Source(source.id.clone()),
            Self::Asset(asset) => CorpusItemRef::Asset(asset.id.clone()),
            Self::Segment(segment) => CorpusItemRef::Segment(segment.id.clone()),
            Self::Representation(representation) => {
                CorpusItemRef::Representation(representation.id.clone())
            }
        }
    }
}

/// Minimal persistence seam for corpus metadata and references.
///
/// Concrete implementations may use SQLite, Postgres, object storage, browser
/// persistence, or another backend. Payload bytes referenced by [`ContentRef`]
/// do not have to live in the same store.
pub trait CorpusStore {
    /// Backend-specific error type.
    type Error: Error + Send + Sync + 'static;

    /// Inserts or replaces one record by its stable typed identity.
    fn upsert(&mut self, record: CorpusRecord) -> std::result::Result<(), Self::Error>;

    /// Loads one record by typed identity.
    fn get(&self, id: &CorpusItemRef) -> std::result::Result<Option<CorpusRecord>, Self::Error>;

    /// Deletes one record and reports whether a record existed.
    fn delete(&mut self, id: &CorpusItemRef) -> std::result::Result<bool, Self::Error>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_support::FixtureError;
    use std::collections::HashMap;

    #[test]
    fn spans_are_half_open_and_validated() {
        let span = Span::new(10, 15).unwrap();
        assert_eq!(span.len(), 5);
        assert!(!span.is_empty());
        assert!(Span::new(15, 10).is_err());
    }

    #[test]
    fn serde_round_trip_preserves_corpus_relationships_and_provenance() {
        let source_id = SourceId::derive(&["file:///corpus"]);
        let asset_id = AssetId::derive(&[source_id.as_str(), "lecture.mp4"]);
        let segment_id = SegmentId::derive(&[asset_id.as_str(), "0", "30000"]);
        let representation = Representation {
            id: RepresentationId::derive(&[segment_id.as_str(), "transcript", "v1"]),
            owner: CorpusItemRef::Segment(segment_id.clone()),
            kind: RepresentationKind::Transcript,
            content_hash: ContentHash::from_bytes(b"hello world"),
            content: None,
            provenance: Provenance {
                operation: "transcribe".into(),
                producer: "fixture-asr".into(),
                producer_version: Some("1.0.0".into()),
                inputs: vec![CorpusItemRef::Segment(segment_id.clone())],
                parameters_hash: Some(ContentHash::from_bytes(b"language=en")),
            },
            metadata: Metadata::new(),
        };
        let record = CorpusRecord::Representation(representation);

        let json = serde_json::to_string(&record).unwrap();
        let decoded: CorpusRecord = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, record);
        assert!(matches!(
            decoded.item_ref(),
            CorpusItemRef::Representation(_)
        ));
    }

    #[derive(Default)]
    struct MemoryStore {
        records: HashMap<CorpusItemRef, CorpusRecord>,
    }

    impl CorpusStore for MemoryStore {
        type Error = FixtureError;

        fn upsert(&mut self, record: CorpusRecord) -> std::result::Result<(), Self::Error> {
            self.records.insert(record.item_ref(), record);
            Ok(())
        }

        fn get(
            &self,
            id: &CorpusItemRef,
        ) -> std::result::Result<Option<CorpusRecord>, Self::Error> {
            Ok(self.records.get(id).cloned())
        }

        fn delete(&mut self, id: &CorpusItemRef) -> std::result::Result<bool, Self::Error> {
            Ok(self.records.remove(id).is_some())
        }
    }

    #[test]
    fn corpus_store_trait_is_backend_neutral() {
        let source = Source {
            id: SourceId::derive(&["https://example.test/feed"]),
            kind: SourceKind::Url,
            uri: "https://example.test/feed".into(),
            metadata: Metadata::new(),
        };
        let record = CorpusRecord::Source(source);
        let id = record.item_ref();
        let mut store = MemoryStore::default();

        store.upsert(record.clone()).unwrap();
        assert_eq!(store.get(&id).unwrap(), Some(record));
        assert!(store.delete(&id).unwrap());
        assert_eq!(store.get(&id).unwrap(), None);
    }
}
