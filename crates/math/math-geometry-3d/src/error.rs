//! The crate error and the finiteness checks that produce it.

use numbers_core::checked_f64_to_f32;
use thiserror::Error;

/// Errors returned when an input cannot satisfy a finite 3D math invariant.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum Geometry3dError {
    /// A supplied scalar was NaN or infinite.
    #[error("{0} must be finite")]
    NonFinite(&'static str),
    /// A vector or quaternion had no direction.
    #[error("{0} must have non-zero magnitude")]
    Degenerate(&'static str),
    /// A matrix cannot be inverted.
    #[error("matrix is singular")]
    SingularMatrix,
    /// A homogeneous matrix was not affine.
    #[error("affine matrix must have bottom row [0, 0, 0, 1]")]
    NonAffineMatrix,
    /// A double-precision value does not fit in the paired f32 contract.
    #[error("{0} is not representable as finite f32")]
    NotRepresentableAsF32(&'static str),
}

/// Result type for this crate.
pub type Result<T> = std::result::Result<T, Geometry3dError>;

pub(crate) fn finite64(value: f64, name: &'static str) -> Result<f64> {
    value
        .is_finite()
        .then_some(value)
        .ok_or(Geometry3dError::NonFinite(name))
}

pub(crate) fn finite32(value: f32, name: &'static str) -> Result<f32> {
    value
        .is_finite()
        .then_some(value)
        .ok_or(Geometry3dError::NonFinite(name))
}

pub(crate) fn as_f32(value: f64, name: &'static str) -> Result<f32> {
    checked_f64_to_f32(value).ok_or(Geometry3dError::NotRepresentableAsF32(name))
}
