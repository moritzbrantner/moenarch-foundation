//! Validation shared by every metadata map.

use std::collections::BTreeMap;

use crate::error::{JobError, Result};

pub(crate) fn insert_metadata(
    metadata: &mut BTreeMap<String, String>,
    key: impl Into<String>,
    value: impl Into<String>,
) -> Result<()> {
    let key = key.into();
    if key.trim().is_empty() {
        return Err(JobError::InvalidArgument(
            "metadata key must not be empty".to_string(),
        ));
    }
    metadata.insert(key, value.into());
    Ok(())
}
