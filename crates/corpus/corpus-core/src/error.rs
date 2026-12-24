//! The crate error and its result alias.

use std::error::Error;
use std::fmt::{Display, Formatter};

/// Errors produced by corpus contract validation helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CorpusContractError {
    /// A typed corpus identifier was empty or whitespace-only.
    EmptyIdentifier {
        /// The identifier family that rejected the value.
        kind: &'static str,
    },
    /// A content hash was not canonical lowercase SHA-256 hexadecimal.
    InvalidSha256,
    /// A half-open range ended before it started.
    InvalidRange {
        /// Inclusive start coordinate.
        start: u64,
        /// Exclusive end coordinate.
        end: u64,
    },
    /// A retrieval query had no usable input.
    InvalidQuery(&'static str),
    /// A dense query vector contained a non-finite value.
    InvalidVectorValue {
        /// Index of the invalid value.
        index: usize,
    },
}

impl Display for CorpusContractError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::EmptyIdentifier { kind } => {
                write!(formatter, "{kind} identifier must not be empty")
            }
            Self::InvalidSha256 => formatter.write_str(
                "content hash must be exactly 64 lowercase hexadecimal SHA-256 characters",
            ),
            Self::InvalidRange { start, end } => {
                write!(formatter, "range end {end} is before start {start}")
            }
            Self::InvalidQuery(message) => write!(formatter, "invalid retrieval query: {message}"),
            Self::InvalidVectorValue { index } => {
                write!(
                    formatter,
                    "dense query vector contains a non-finite value at index {index}"
                )
            }
        }
    }
}

impl Error for CorpusContractError {}

/// Result type for validating and constructing corpus contracts.
pub type ContractResult<T> = std::result::Result<T, CorpusContractError>;
