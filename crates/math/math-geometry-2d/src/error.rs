//! The crate error and its result alias.

#[derive(Debug, Clone, PartialEq, Eq)]
/// Error type for validated 2D geometry contracts.
pub enum GeometryError {
    /// Invalid dimensions.
    InvalidDimensions {
        /// Width in pixels.
        width: u32,
        /// Height in pixels.
        height: u32,
    },
    /// Invalid argument.
    InvalidArgument(String),
}

impl std::fmt::Display for GeometryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidDimensions { width, height } => {
                write!(f, "invalid dimensions: {width}x{height}")
            }
            Self::InvalidArgument(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for GeometryError {}

impl From<GeometryError> for media_core::DetectError {
    fn from(value: GeometryError) -> Self {
        Self::InvalidArgument(value.to_string())
    }
}

/// Result type for 2D geometry operations.
pub type Result<T> = std::result::Result<T, GeometryError>;

pub(crate) fn invalid_argument(message: impl Into<String>) -> GeometryError {
    GeometryError::InvalidArgument(message.into())
}
