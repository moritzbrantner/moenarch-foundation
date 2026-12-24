//! Derived record identifiers and content hashes.

use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::error::{ContractResult, CorpusContractError};

fn push_hex(output: &mut String, bytes: &[u8]) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    output.reserve(bytes.len() * 2);
    for byte in bytes {
        output.push(HEX[(byte >> 4) as usize] as char);
        output.push(HEX[(byte & 0x0f) as usize] as char);
    }
}

fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut output = String::with_capacity(64);
    push_hex(&mut output, &digest);
    output
}

fn hash_component(hasher: &mut Sha256, component: &[u8]) {
    hasher.update((component.len() as u64).to_be_bytes());
    hasher.update(component);
}

fn derive_identifier(namespace: &str, parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    hash_component(&mut hasher, namespace.as_bytes());
    for part in parts {
        hash_component(&mut hasher, part.as_bytes());
    }
    let digest = hasher.finalize();
    let mut value = String::with_capacity(namespace.len() + 1 + 64);
    value.push_str(namespace);
    value.push(':');
    push_hex(&mut value, &digest);
    value
}

macro_rules! typed_id {
    ($name:ident, $namespace:literal, $kind:literal) => {
        #[doc = concat!("Stable typed identifier for a corpus ", $kind, ".")]
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            #[doc = concat!("Creates a ", $kind, " identifier from an existing stable value.")]
            pub fn new(value: impl Into<String>) -> ContractResult<Self> {
                let value = value.into();
                if value.trim().is_empty() {
                    return Err(CorpusContractError::EmptyIdentifier { kind: $kind });
                }
                Ok(Self(value))
            }

            /// Derives a deterministic identifier from length-delimited components.
            ///
            /// Length delimiters make component boundaries significant, so `['ab', 'c']`
            /// and `['a', 'bc']` cannot alias merely through concatenation.
            #[must_use]
            pub fn derive(parts: &[&str]) -> Self {
                Self(derive_identifier($namespace, parts))
            }

            /// Returns the identifier as its stable string representation.
            #[must_use]
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl Display for $name {
            fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
                formatter.write_str(&self.0)
            }
        }
    };
}

typed_id!(SourceId, "source", "source");

typed_id!(AssetId, "asset", "asset");

typed_id!(SegmentId, "segment", "segment");

typed_id!(RepresentationId, "representation", "representation");

/// Canonical lowercase SHA-256 identity of immutable content bytes.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct ContentHash(String);

impl ContentHash {
    /// Computes a SHA-256 content hash.
    #[must_use]
    pub fn from_bytes(bytes: impl AsRef<[u8]>) -> Self {
        Self(sha256_hex(bytes.as_ref()))
    }

    /// Parses a canonical lowercase SHA-256 hexadecimal hash.
    pub fn parse(value: impl Into<String>) -> ContractResult<Self> {
        let value = value.into();
        let valid = value.len() == 64
            && value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte));
        if !valid {
            return Err(CorpusContractError::InvalidSha256);
        }
        Ok(Self(value))
    }

    /// Returns the canonical lowercase hexadecimal value.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl Display for ContentHash {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_hash_is_canonical_sha256() {
        let hash = ContentHash::from_bytes(b"hello");
        assert_eq!(
            hash.as_str(),
            "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
        );
        assert_eq!(ContentHash::parse(hash.to_string()).unwrap(), hash);
        assert!(ContentHash::parse("ABC").is_err());
    }

    #[test]
    fn derived_ids_preserve_component_boundaries() {
        let first = AssetId::derive(&["ab", "c"]);
        let second = AssetId::derive(&["a", "bc"]);
        assert_ne!(first, second);
        assert_eq!(first, AssetId::derive(&["ab", "c"]));
        assert!(AssetId::new("   ").is_err());
    }
}
