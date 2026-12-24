//! The crate error and its result alias.

use std::path::PathBuf;

use thiserror::Error;

#[derive(Debug, Error)]
pub enum OnnxRuntimeError {
    #[error("ONNX Runtime support is unavailable in this build")]
    Unavailable,
    #[error("invalid ONNX runtime argument: {0}")]
    InvalidArgument(String),
    #[error("invalid ONNX tensor shape: {0}")]
    InvalidTensorShape(String),
    #[error("unsupported ONNX tensor type: {0}")]
    UnsupportedTensorType(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("ONNX Runtime source error: {0}")]
    Source(String),
    /// The ONNX Runtime shared library could not be loaded at all.
    #[error(
        "ONNX Runtime unavailable: cannot load `{}` ({reason}); set ORT_DYLIB_PATH to an ONNX Runtime >= {required} shared library",
        path.display()
    )]
    RuntimeUnavailable {
        path: PathBuf,
        reason: String,
        required: String,
    },
    /// The ONNX Runtime shared library loaded but is older than `ort` requires.
    #[error(
        "ONNX Runtime unavailable: version {found} at `{}` < required {required}; set ORT_DYLIB_PATH to an ONNX Runtime >= {required} shared library",
        path.display()
    )]
    RuntimeTooOld {
        path: PathBuf,
        found: String,
        required: String,
    },
}

pub type Result<T> = std::result::Result<T, OnnxRuntimeError>;
