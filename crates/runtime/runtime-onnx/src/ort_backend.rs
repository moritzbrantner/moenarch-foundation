//! Conversions between `ort` types and the crate types, and loading of the shared library.

use crate::environment::onnx_runtime_library_path;
use crate::error::{OnnxRuntimeError, Result};
use crate::metadata::{OnnxDimension, OnnxIoInfo, OnnxSessionMetadata};
use crate::tensor::{OnnxTensor, OnnxTensorElementType, OnnxTensorValue};

pub(crate) fn session_metadata(session: &ort::session::Session) -> OnnxSessionMetadata {
    OnnxSessionMetadata {
        inputs: session.inputs().iter().map(io_info).collect(),
        outputs: session.outputs().iter().map(io_info).collect(),
    }
}

fn io_info(outlet: &ort::value::Outlet) -> OnnxIoInfo {
    match outlet.dtype() {
        ort::value::ValueType::Tensor {
            ty,
            shape,
            dimension_symbols,
        } => OnnxIoInfo {
            name: outlet.name().to_string(),
            element_type: element_type_from_ort(*ty),
            dimensions: shape
                .iter()
                .enumerate()
                .map(|(index, dim)| {
                    if *dim >= 0 {
                        OnnxDimension::Fixed(*dim as usize)
                    } else {
                        dimension_symbols
                            .get(index)
                            .filter(|symbol| !symbol.is_empty())
                            .cloned()
                            .map(OnnxDimension::Symbolic)
                            .unwrap_or(OnnxDimension::Unknown)
                    }
                })
                .collect(),
        },
        _ => OnnxIoInfo {
            name: outlet.name().to_string(),
            element_type: None,
            dimensions: Vec::new(),
        },
    }
}

pub(crate) fn extract_tensor_value(value: &ort::value::DynValue) -> Result<OnnxTensorValue> {
    match value.dtype() {
        ort::value::ValueType::Tensor { ty, .. } => match ty {
            ort::value::TensorElementType::Float32 => {
                let (shape, values) = value.try_extract_tensor::<f32>().map_err(ort_error)?;
                Ok(OnnxTensorValue::F32(OnnxTensor::new(
                    shape_from_ort(shape)?,
                    values.to_vec(),
                )?))
            }
            ort::value::TensorElementType::Int64 => {
                let (shape, values) = value.try_extract_tensor::<i64>().map_err(ort_error)?;
                Ok(OnnxTensorValue::I64(OnnxTensor::new(
                    shape_from_ort(shape)?,
                    values.to_vec(),
                )?))
            }
            ort::value::TensorElementType::Int32 => {
                let (shape, values) = value.try_extract_tensor::<i32>().map_err(ort_error)?;
                Ok(OnnxTensorValue::I32(OnnxTensor::new(
                    shape_from_ort(shape)?,
                    values.to_vec(),
                )?))
            }
            ort::value::TensorElementType::Uint8 => {
                let (shape, values) = value.try_extract_tensor::<u8>().map_err(ort_error)?;
                Ok(OnnxTensorValue::U8(OnnxTensor::new(
                    shape_from_ort(shape)?,
                    values.to_vec(),
                )?))
            }
            other => Err(OnnxRuntimeError::UnsupportedTensorType(format!("{other}"))),
        },
        other => Err(OnnxRuntimeError::UnsupportedTensorType(format!(
            "{other:?}"
        ))),
    }
}

fn shape_from_ort(shape: &ort::value::Shape) -> Result<Vec<usize>> {
    shape
        .iter()
        .map(|dim| {
            usize::try_from(*dim).map_err(|_| {
                OnnxRuntimeError::InvalidTensorShape(format!(
                    "ONNX output shape contains negative dimension {dim}"
                ))
            })
        })
        .collect()
}

pub(crate) fn shape_to_i64(shape: &[usize]) -> Result<Vec<i64>> {
    shape
        .iter()
        .map(|dim| {
            i64::try_from(*dim).map_err(|_| {
                OnnxRuntimeError::InvalidTensorShape(format!(
                    "ONNX input shape dimension {dim} does not fit in i64"
                ))
            })
        })
        .collect()
}

fn element_type_from_ort(ty: ort::value::TensorElementType) -> Option<OnnxTensorElementType> {
    match ty {
        ort::value::TensorElementType::Float32 => Some(OnnxTensorElementType::F32),
        ort::value::TensorElementType::Int64 => Some(OnnxTensorElementType::I64),
        ort::value::TensorElementType::Int32 => Some(OnnxTensorElementType::I32),
        ort::value::TensorElementType::Uint8 => Some(OnnxTensorElementType::U8),
        _ => None,
    }
}

/// Names this crate in ONNX Runtime logs.
pub(crate) const RUNTIME_NAME: &str = "moenarch-runtime-onnx";

/// The process-wide ONNX Runtime environment that every session is built in.
pub(crate) fn onnx_environment() -> Result<&'static ort::environment::Environment> {
    static ENVIRONMENT: std::sync::OnceLock<ort::environment::Environment> =
        std::sync::OnceLock::new();
    if let Some(environment) = ENVIRONMENT.get() {
        return Ok(environment);
    }
    // Load the dylib explicitly so a missing or too-old ONNX Runtime is a typed error.
    // `ort::init()` loads it lazily inside `ort::api()` and panics on failure; ort
    // rc.12 deadlocked there instead, because building the load error re-entered `api()`.
    let environment = ort::init_from(onnx_runtime_library_path())
        .map_err(runtime_load_error)?
        .with_name(RUNTIME_NAME)
        .build()
        .map_err(ort_error)?;
    Ok(ENVIRONMENT.get_or_init(|| environment))
}

/// The minimum ONNX Runtime release the linked `ort` API level requires.
fn required_runtime_version() -> String {
    format!("1.{}", ort::MINOR_VERSION)
}

fn runtime_load_error(error: ort::LoadDynamicError) -> OnnxRuntimeError {
    let required = required_runtime_version();
    match error {
        ort::LoadDynamicError::BadVersion { version_str, path } => {
            OnnxRuntimeError::RuntimeTooOld {
                path,
                found: version_str,
                required,
            }
        }
        ort::LoadDynamicError::Dlopen { error, path } => OnnxRuntimeError::RuntimeUnavailable {
            path,
            reason: error.to_string(),
            required,
        },
        ort::LoadDynamicError::MissingApi { path } => OnnxRuntimeError::RuntimeUnavailable {
            path,
            reason: "the library does not export `OrtGetApiBase`".to_string(),
            required,
        },
        ort::LoadDynamicError::InvalidVersionString => OnnxRuntimeError::RuntimeUnavailable {
            path: onnx_runtime_library_path(),
            reason: "the library reports a malformed version string".to_string(),
            required,
        },
    }
}

pub(crate) fn ort_error<T>(error: ort::Error<T>) -> OnnxRuntimeError {
    OnnxRuntimeError::Source(error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn too_old_onnx_runtime_is_a_typed_version_error() {
        let error = runtime_load_error(ort::LoadDynamicError::BadVersion {
            version_str: "1.23.2".to_string(),
            path: PathBuf::from("/usr/lib/libonnxruntime.so.1.23.2"),
        });
        let OnnxRuntimeError::RuntimeTooOld {
            found, required, ..
        } = &error
        else {
            panic!("expected RuntimeTooOld, got {error:?}");
        };
        assert_eq!(found, "1.23.2");
        assert_eq!(required, &required_runtime_version());
        let message = error.to_string();
        assert!(message.contains("version 1.23.2"), "{message}");
        assert!(message.contains("ORT_DYLIB_PATH"), "{message}");
    }
}
