#![doc = include_str!("../README.md")]

mod environment;
mod error;
mod metadata;
mod model_proto;
#[cfg(feature = "onnxruntime")]
mod ort_backend;
mod outputs;
mod session;
mod tensor;

pub use error::{OnnxRuntimeError, Result};
#[doc(hidden)]
pub use metadata::inspect_model_graph_diagnostics;
pub use metadata::{
    input_name, inspect_model_metadata, output_name, OnnxDimension, OnnxIoInfo, OnnxSessionMetadata,
};
pub use outputs::{
    f32_output_by_name_or_index, f32_output_by_preferred_name_or_index, first_f32_output,
    i64_output_by_name_or_index,
};
pub use session::{
    from_file_cpu_single_threaded, from_file_cpu_single_threaded_with_diagnostics,
    OnnxExecutionProvider, OnnxGraphOptimization, OnnxRunner, OnnxSession, OnnxSessionOptions,
};
pub use tensor::{
    single_f32_input, single_i64_input, OnnxF32Tensor, OnnxI32Tensor, OnnxI64Tensor,
    OnnxNamedTensor, OnnxTensor, OnnxTensorElement, OnnxTensorElementType, OnnxTensorValue,
    OnnxU8Tensor,
};
