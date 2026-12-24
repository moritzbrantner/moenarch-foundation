//! Mapping of invalid input and kernel errors to the shared error type.

use graph_kernels::PageRankError;
use media_core::DetectError;

pub(crate) fn page_rank_error(error: PageRankError) -> DetectError {
    let message = match error {
        PageRankError::InvalidDamping => "page-rank damping must be finite and between 0 and 1",
        PageRankError::InvalidTolerance => "page-rank tolerance must be finite and non-negative",
        PageRankError::ZeroIterations => "page-rank max iterations must be greater than zero",
    };
    invalid_argument(message)
}

pub(crate) fn invalid_argument(message: impl Into<String>) -> DetectError {
    DetectError::InvalidArgument(message.into())
}
