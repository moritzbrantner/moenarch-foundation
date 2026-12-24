//! Input and output descriptions of a model, from a session or from the model file alone.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{OnnxRuntimeError, Result};
use crate::model_proto::{parse_model_graph_diagnostics, parse_model_metadata};
use crate::tensor::OnnxTensorElementType;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnnxDimension {
    Fixed(usize),
    Symbolic(String),
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnnxIoInfo {
    pub name: String,
    pub element_type: Option<OnnxTensorElementType>,
    pub dimensions: Vec<OnnxDimension>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct OnnxSessionMetadata {
    pub inputs: Vec<OnnxIoInfo>,
    pub outputs: Vec<OnnxIoInfo>,
}

pub fn inspect_model_metadata(path: impl AsRef<Path>) -> Result<OnnxSessionMetadata> {
    let bytes = std::fs::read(path)?;
    parse_model_metadata(&bytes)
}

#[doc(hidden)]
pub fn inspect_model_graph_diagnostics(path: impl AsRef<Path>) -> Result<Vec<String>> {
    let bytes = std::fs::read(path)?;
    Ok(parse_model_graph_diagnostics(&bytes)?.to_lines())
}

pub fn input_name(metadata: &OnnxSessionMetadata, index: usize) -> Result<&str> {
    metadata
        .inputs
        .get(index)
        .map(|input| input.name.as_str())
        .ok_or_else(|| OnnxRuntimeError::InvalidArgument(format!("missing ONNX input #{index}")))
}

pub fn output_name(metadata: &OnnxSessionMetadata, index: usize) -> Result<&str> {
    metadata
        .outputs
        .get(index)
        .map(|output| output.name.as_str())
        .ok_or_else(|| OnnxRuntimeError::InvalidArgument(format!("missing ONNX output #{index}")))
}
