//! Construction of the shared error type.

use media_core::DetectError;

pub(crate) fn invalid_argument(message: impl Into<String>) -> DetectError {
    DetectError::InvalidArgument(message.into())
}
