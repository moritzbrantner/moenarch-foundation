//! Validated dense tensors and the named values exchanged with a session.

use serde::{Deserialize, Serialize};

use crate::error::{OnnxRuntimeError, Result};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnnxTensorElementType {
    F32,
    I64,
    I32,
    U8,
}

pub trait OnnxTensorElement: Clone + std::fmt::Debug + Send + Sync + 'static {
    fn validate_values(_values: &[Self]) -> Result<()> {
        Ok(())
    }
}

impl OnnxTensorElement for f32 {
    fn validate_values(values: &[Self]) -> Result<()> {
        if values.iter().any(|value| !value.is_finite()) {
            return Err(OnnxRuntimeError::InvalidArgument(
                "f32 tensor values must be finite".to_string(),
            ));
        }
        Ok(())
    }
}

impl OnnxTensorElement for i64 {}

impl OnnxTensorElement for i32 {}

impl OnnxTensorElement for u8 {}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnnxTensor<T> {
    pub shape: Vec<usize>,
    pub values: Vec<T>,
}

impl<T: OnnxTensorElement> OnnxTensor<T> {
    pub fn new(shape: Vec<usize>, values: Vec<T>) -> Result<Self> {
        let expected = element_count(&shape)?;
        if expected != values.len() {
            return Err(OnnxRuntimeError::InvalidTensorShape(format!(
                "shape {shape:?} expects {expected} value(s), got {}",
                values.len()
            )));
        }
        T::validate_values(&values)?;
        Ok(Self { shape, values })
    }
}

pub type OnnxF32Tensor = OnnxTensor<f32>;

pub type OnnxI64Tensor = OnnxTensor<i64>;

pub type OnnxI32Tensor = OnnxTensor<i32>;

pub type OnnxU8Tensor = OnnxTensor<u8>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum OnnxTensorValue {
    F32(OnnxF32Tensor),
    I64(OnnxI64Tensor),
    I32(OnnxI32Tensor),
    U8(OnnxU8Tensor),
}

impl OnnxTensorValue {
    pub fn element_type(&self) -> OnnxTensorElementType {
        match self {
            Self::F32(_) => OnnxTensorElementType::F32,
            Self::I64(_) => OnnxTensorElementType::I64,
            Self::I32(_) => OnnxTensorElementType::I32,
            Self::U8(_) => OnnxTensorElementType::U8,
        }
    }

    pub fn shape(&self) -> &[usize] {
        match self {
            Self::F32(tensor) => &tensor.shape,
            Self::I64(tensor) => &tensor.shape,
            Self::I32(tensor) => &tensor.shape,
            Self::U8(tensor) => &tensor.shape,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct OnnxNamedTensor {
    pub name: String,
    pub tensor: OnnxTensorValue,
}

pub fn single_f32_input(
    name: impl Into<String>,
    shape: Vec<usize>,
    values: Vec<f32>,
) -> Result<OnnxNamedTensor> {
    Ok(OnnxNamedTensor {
        name: name.into(),
        tensor: OnnxTensorValue::F32(OnnxTensor::new(shape, values)?),
    })
}

pub fn single_i64_input(
    name: impl Into<String>,
    shape: Vec<usize>,
    values: Vec<i64>,
) -> Result<OnnxNamedTensor> {
    Ok(OnnxNamedTensor {
        name: name.into(),
        tensor: OnnxTensorValue::I64(OnnxTensor::new(shape, values)?),
    })
}

fn element_count(shape: &[usize]) -> Result<usize> {
    shape.iter().try_fold(1usize, |acc, dim| {
        acc.checked_mul(*dim).ok_or_else(|| {
            OnnxRuntimeError::InvalidTensorShape(format!(
                "shape {shape:?} element count overflowed"
            ))
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tensor_shape_validation_rejects_mismatched_element_counts() {
        let err = OnnxF32Tensor::new(vec![2, 2], vec![1.0, 2.0, 3.0]).unwrap_err();
        assert!(matches!(err, OnnxRuntimeError::InvalidTensorShape(_)));
    }

    #[test]
    fn f32_tensor_validation_rejects_nan_and_inf() {
        assert!(OnnxF32Tensor::new(vec![1], vec![f32::NAN]).is_err());
        assert!(OnnxF32Tensor::new(vec![1], vec![f32::INFINITY]).is_err());
    }
}
