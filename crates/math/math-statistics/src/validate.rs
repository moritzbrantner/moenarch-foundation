//! Input checks shared by the estimators.

use media_core::{DetectError, Result};

pub(crate) fn invalid_argument(message: impl Into<String>) -> DetectError {
    DetectError::InvalidArgument(message.into())
}

pub(crate) fn validate_series(values: &[f64], name: &str) -> Result<()> {
    if values.is_empty() {
        return Err(invalid_argument(format!("{name} must not be empty")));
    }
    if values.iter().any(|value| !value.is_finite()) {
        return Err(invalid_argument(format!("{name} values must be finite")));
    }
    Ok(())
}

pub(crate) fn validate_pair(left: &[f64], right: &[f64]) -> Result<()> {
    validate_series(left, "left series")?;
    validate_series(right, "right series")?;
    if left.len() != right.len() {
        return Err(invalid_argument("series lengths must match"));
    }
    Ok(())
}

pub(crate) fn validate_window(window: usize, len: usize) -> Result<()> {
    if window == 0 {
        return Err(invalid_argument("rolling window must be greater than zero"));
    }
    if window > len {
        return Err(invalid_argument(
            "rolling window must not exceed series length",
        ));
    }
    Ok(())
}
