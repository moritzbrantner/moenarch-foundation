//! Input checks shared by the signal operations.

use media_core::{DetectError, Result};

pub(crate) fn invalid_argument(message: impl Into<String>) -> DetectError {
    DetectError::InvalidArgument(message.into())
}

pub(crate) fn validate_samples(samples: &[f32], label: &str) -> Result<()> {
    if samples.iter().any(|sample| !sample.is_finite()) {
        return Err(invalid_argument(format!("{label} must be finite")));
    }
    Ok(())
}
