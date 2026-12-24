//! Opening and running ONNX Runtime sessions.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::environment::SessionLoadDiagnostics;
use crate::error::{OnnxRuntimeError, Result};
use crate::metadata::OnnxSessionMetadata;
use crate::tensor::OnnxNamedTensor;

#[cfg(feature = "onnxruntime")]
use {
    crate::environment::OnnxRuntimeLoadMode,
    crate::ort_backend::{
        extract_tensor_value, onnx_environment, ort_error, session_metadata, shape_to_i64,
    },
    crate::tensor::OnnxTensorValue,
    std::sync::Mutex,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct OnnxSessionOptions {
    pub graph_optimization: OnnxGraphOptimization,
    pub execution_provider: OnnxExecutionProvider,
}

impl Default for OnnxSessionOptions {
    fn default() -> Self {
        Self {
            graph_optimization: OnnxGraphOptimization::Default,
            execution_provider: OnnxExecutionProvider::Cpu,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnnxExecutionProvider {
    Cpu,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnnxGraphOptimization {
    Default,
    Disable,
}

pub trait OnnxRunner {
    fn metadata(&self) -> Result<OnnxSessionMetadata>;
    fn run(&mut self, inputs: Vec<OnnxNamedTensor>) -> Result<Vec<OnnxNamedTensor>>;
}

#[derive(Debug)]
pub struct OnnxSession {
    #[cfg(feature = "onnxruntime")]
    session: Mutex<ort::session::Session>,
}

impl OnnxSession {
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self> {
        Self::from_file_with_options(path, OnnxSessionOptions::default())
    }

    pub fn from_file_cpu_single_threaded(path: impl AsRef<Path>) -> Result<Self> {
        from_file_cpu_single_threaded(path)
    }

    pub fn from_file_cpu_single_threaded_with_diagnostics(path: impl AsRef<Path>) -> Result<Self> {
        from_file_cpu_single_threaded_with_diagnostics(path)
    }

    pub fn from_file_with_options(
        path: impl AsRef<Path>,
        options: OnnxSessionOptions,
    ) -> Result<Self> {
        from_file_impl(
            path.as_ref(),
            options,
            false,
            SessionLoadDiagnostics::from_env()?,
        )
    }
}

pub fn from_file_cpu_single_threaded(path: impl AsRef<Path>) -> Result<OnnxSession> {
    from_file_impl(
        path.as_ref(),
        OnnxSessionOptions {
            graph_optimization: OnnxGraphOptimization::Disable,
            execution_provider: OnnxExecutionProvider::Cpu,
        },
        true,
        SessionLoadDiagnostics::from_env()?,
    )
}

pub fn from_file_cpu_single_threaded_with_diagnostics(
    path: impl AsRef<Path>,
) -> Result<OnnxSession> {
    from_file_impl(
        path.as_ref(),
        OnnxSessionOptions {
            graph_optimization: OnnxGraphOptimization::Disable,
            execution_provider: OnnxExecutionProvider::Cpu,
        },
        true,
        SessionLoadDiagnostics::from_env()?,
    )
}

#[cfg_attr(not(feature = "onnxruntime"), allow(dead_code))]
fn diagnostic_stage(enabled: bool, stage: &str) {
    if diagnostic_stage_line(enabled, stage).is_some() {
        eprintln!("{stage}");
    }
}

#[cfg_attr(not(any(feature = "onnxruntime", test)), allow(dead_code))]
pub(crate) fn diagnostic_stage_line(enabled: bool, stage: &str) -> Option<&str> {
    enabled.then_some(stage)
}

#[cfg(not(feature = "onnxruntime"))]
fn from_file_impl(
    _path: &Path,
    _options: OnnxSessionOptions,
    _single_threaded: bool,
    _diagnostics: SessionLoadDiagnostics,
) -> Result<OnnxSession> {
    Err(OnnxRuntimeError::Unavailable)
}

#[cfg(feature = "onnxruntime")]
fn from_file_impl(
    path: &Path,
    options: OnnxSessionOptions,
    single_threaded: bool,
    diagnostics: SessionLoadDiagnostics,
) -> Result<OnnxSession> {
    if !path.is_file() {
        return Err(OnnxRuntimeError::InvalidArgument(format!(
            "ONNX model file `{}` does not exist",
            path.display()
        )));
    }

    diagnostic_stage(diagnostics.enabled, "onnxSessionBuilder=begin");
    let mut builder = ort::session::Session::builder(onnx_environment()?).map_err(ort_error)?;
    diagnostic_stage(diagnostics.enabled, "onnxSessionBuilder=ok");
    if let Some(level) = diagnostics.log_level {
        builder = builder.with_log_level(level).map_err(ort_error)?;
    }
    if let Some(verbosity) = diagnostics.log_verbosity {
        builder = builder.with_log_verbosity(verbosity).map_err(ort_error)?;
    }
    if diagnostics.enabled {
        builder = builder
            .with_log_id("video-analysis-speaker-embedding")
            .map_err(ort_error)?;
    }
    if let Some(path) = &diagnostics.optimized_model_path {
        builder = builder.with_optimized_model_path(path).map_err(ort_error)?;
    }
    let builder = match options.graph_optimization {
        OnnxGraphOptimization::Default => builder,
        OnnxGraphOptimization::Disable => {
            let builder = builder
                .with_optimization_level(ort::session::builder::GraphOptimizationLevel::Disable)
                .map_err(ort_error)?;
            diagnostic_stage(diagnostics.enabled, "onnxSessionGraphOptimization=disabled");
            builder
        }
    };
    let mut builder = match options.execution_provider {
        OnnxExecutionProvider::Cpu => {
            let builder = builder
                .with_no_environment_execution_providers()
                .map_err(ort_error)?;
            let builder = builder
                .with_execution_providers([ort::ep::CPU::default().build()])
                .map_err(ort_error)?;
            diagnostic_stage(diagnostics.enabled, "onnxSessionExecutionProviders=cpu");
            builder
        }
    };
    if single_threaded {
        builder = builder.with_intra_threads(1).map_err(ort_error)?;
        diagnostic_stage(diagnostics.enabled, "onnxSessionIntraThreads=1");
        builder = builder.with_inter_threads(1).map_err(ort_error)?;
        diagnostic_stage(diagnostics.enabled, "onnxSessionInterThreads=1");
        builder = builder.with_parallel_execution(false).map_err(ort_error)?;
        diagnostic_stage(diagnostics.enabled, "onnxSessionParallelExecution=false");
        builder = builder.with_memory_pattern(false).map_err(ort_error)?;
        diagnostic_stage(diagnostics.enabled, "onnxSessionMemoryPattern=false");
    }
    if diagnostics.disable_spinning {
        builder = builder.with_intra_op_spinning(false).map_err(ort_error)?;
        diagnostic_stage(diagnostics.enabled, "onnxSessionIntraOpSpinning=false");
        builder = builder.with_inter_op_spinning(false).map_err(ort_error)?;
        diagnostic_stage(diagnostics.enabled, "onnxSessionInterOpSpinning=false");
    }
    diagnostic_stage(
        diagnostics.enabled,
        &format!("onnxLoadMode={}", diagnostics.load_mode.as_str()),
    );
    diagnostic_stage(diagnostics.enabled, "onnxSessionCommit=begin");
    let session = match diagnostics.load_mode {
        OnnxRuntimeLoadMode::File => builder.commit_from_file(path).map_err(ort_error)?,
        OnnxRuntimeLoadMode::Memory => {
            let bytes = std::fs::read(path)?;
            builder.commit_from_memory(&bytes).map_err(ort_error)?
        }
    };
    diagnostic_stage(diagnostics.enabled, "onnxSessionCommit=ok");
    Ok(OnnxSession {
        session: Mutex::new(session),
    })
}

#[cfg(not(feature = "onnxruntime"))]
impl OnnxRunner for OnnxSession {
    fn metadata(&self) -> Result<OnnxSessionMetadata> {
        Err(OnnxRuntimeError::Unavailable)
    }

    fn run(&mut self, _inputs: Vec<OnnxNamedTensor>) -> Result<Vec<OnnxNamedTensor>> {
        Err(OnnxRuntimeError::Unavailable)
    }
}

#[cfg(feature = "onnxruntime")]
impl OnnxRunner for OnnxSession {
    fn metadata(&self) -> Result<OnnxSessionMetadata> {
        let session = self
            .session
            .lock()
            .map_err(|_| OnnxRuntimeError::Source("ONNX session mutex was poisoned".to_string()))?;
        Ok(session_metadata(&session))
    }

    fn run(&mut self, inputs: Vec<OnnxNamedTensor>) -> Result<Vec<OnnxNamedTensor>> {
        use std::borrow::Cow;

        use ort::session::SessionInputValue;
        use ort::value::Tensor;

        let mut ort_inputs = Vec::<(Cow<'_, str>, SessionInputValue<'_>)>::new();
        for input in inputs {
            let name = Cow::from(input.name);
            let value: SessionInputValue<'_> = match input.tensor {
                OnnxTensorValue::F32(tensor) => {
                    Tensor::<f32>::from_array((shape_to_i64(&tensor.shape)?, tensor.values))
                        .map_err(ort_error)?
                        .into()
                }
                OnnxTensorValue::I64(tensor) => {
                    Tensor::<i64>::from_array((shape_to_i64(&tensor.shape)?, tensor.values))
                        .map_err(ort_error)?
                        .into()
                }
                OnnxTensorValue::I32(tensor) => {
                    Tensor::<i32>::from_array((shape_to_i64(&tensor.shape)?, tensor.values))
                        .map_err(ort_error)?
                        .into()
                }
                OnnxTensorValue::U8(tensor) => {
                    Tensor::<u8>::from_array((shape_to_i64(&tensor.shape)?, tensor.values))
                        .map_err(ort_error)?
                        .into()
                }
            };
            ort_inputs.push((name, value));
        }

        let mut session = self
            .session
            .lock()
            .map_err(|_| OnnxRuntimeError::Source("ONNX session mutex was poisoned".to_string()))?;
        let outputs = session.run(ort_inputs).map_err(ort_error)?;
        let mut named = Vec::with_capacity(outputs.len());
        for (name, value) in outputs {
            named.push(OnnxNamedTensor {
                name: name.to_string(),
                tensor: extract_tensor_value(&value)?,
            });
        }
        Ok(named)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(not(feature = "onnxruntime"))]
    #[test]
    fn no_feature_session_construction_returns_unavailable() {
        let err = OnnxSession::from_file("missing.onnx").unwrap_err();
        assert!(matches!(err, OnnxRuntimeError::Unavailable));
    }

    #[cfg(feature = "onnxruntime")]
    #[test]
    fn missing_model_path_returns_typed_error() {
        let err = OnnxSession::from_file("missing.onnx").unwrap_err();
        assert!(matches!(err, OnnxRuntimeError::InvalidArgument(_)));
    }
}
