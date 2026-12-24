//! The operation surface every package exposes to its CLI, server, and WASM adapters.

mod error;
mod execution;
mod operation;
mod response;
mod schema;

pub use error::{
    parse_surface_error, parse_surface_input, require_non_empty, validate_matching_lengths,
    validate_max_items, SurfaceError,
};
pub use execution::{
    surface_execution_plan_value, SurfaceArtifactExpectation, SurfaceExecutionMode,
    SurfaceExecutionPlan, SurfaceModelContext, SurfaceModelExecutionPreference,
    SurfaceRuntimeContext, SurfaceRuntimeKind, SurfaceSideEffect, SurfaceSideEffectPolicy,
    SurfaceStorageContext,
};
pub use operation::{
    add_surface_operation_schema_extension, attach_landscape_contract,
    landscape_operation_contract_value, primary_workflow_operation, set_surface_operation_curation,
    surface_operation, surface_operation_with_execution_plan, surface_operation_with_landscape,
    OperationMetadata, PackageSurface, SurfaceOperation, SurfaceOperationCuration,
    SurfaceOperationRole,
};
pub use response::{
    describe_surface_response, ensure_structured_surface_value, structured_operation_response,
    structured_surface_response, structured_surface_value, surface_response, SurfaceRequest,
    SurfaceResponse,
};
pub use schema::{operation_category, surface_input_schema, surface_output_schema};
