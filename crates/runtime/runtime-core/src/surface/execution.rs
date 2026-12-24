//! How an operation runs: mode, side effects, runtime, storage, and model access.

use serde::{Deserialize, Serialize};

use crate::capabilities::RuntimeRequirement;
use crate::ids::OperationId;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SurfaceExecutionMode {
    InMemory,
    PlannedJob,
    BackgroundJob,
    ExternalCommand,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SurfaceSideEffect {
    None,
    ReadsFiles,
    WritesFiles,
    Network,
    ExternalProcess,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceArtifactExpectation {
    pub id: String,
    pub kind: String,
    pub media_type: String,
    pub required: bool,
    pub description: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceExecutionPlan {
    pub operation: OperationId,
    pub mode: SurfaceExecutionMode,
    pub side_effects: Vec<SurfaceSideEffect>,
    pub cancellable: bool,
    pub progress_unit: Option<String>,
    pub expected_artifacts: Vec<SurfaceArtifactExpectation>,
    pub requirements: Vec<RuntimeRequirement>,
    pub max_recommended_input_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceRuntimeContext {
    pub runtime: SurfaceRuntimeKind,
    pub side_effects: SurfaceSideEffectPolicy,
    pub storage: SurfaceStorageContext,
    pub model: SurfaceModelContext,
}

impl SurfaceRuntimeContext {
    pub fn no_side_effects(runtime: SurfaceRuntimeKind) -> Self {
        Self {
            runtime,
            side_effects: SurfaceSideEffectPolicy::none(),
            storage: SurfaceStorageContext::default(),
            model: SurfaceModelContext::plan_only(),
        }
    }

    pub fn compatibility_no_side_effects() -> Self {
        Self::no_side_effects(SurfaceRuntimeKind::Unknown)
    }

    pub fn allows_model_auto_setup(&self) -> bool {
        self.model.auto_setup
            && self.side_effects.allow_reads
            && self.side_effects.allow_writes
            && self.side_effects.allow_network
            && self.storage.model_root.is_some()
            && self.runtime.can_setup_models()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SurfaceRuntimeKind {
    NativeCli,
    NativeServer,
    Wasm,
    Browser,
    Mobile,
    Unknown,
}

impl SurfaceRuntimeKind {
    pub fn can_setup_models(&self) -> bool {
        matches!(self, Self::NativeCli | Self::NativeServer)
    }

    pub fn can_run_external_processes(&self) -> bool {
        matches!(self, Self::NativeCli | Self::NativeServer)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceSideEffectPolicy {
    pub allow_reads: bool,
    pub allow_writes: bool,
    pub allow_network: bool,
    pub allow_external_process: bool,
    pub max_download_bytes: Option<u64>,
}

impl SurfaceSideEffectPolicy {
    pub fn none() -> Self {
        Self {
            allow_reads: false,
            allow_writes: false,
            allow_network: false,
            allow_external_process: false,
            max_download_bytes: None,
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceStorageContext {
    pub cache_root: Option<String>,
    pub artifact_root: Option<String>,
    pub model_root: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceModelContext {
    pub auto_setup: bool,
    pub preference: SurfaceModelExecutionPreference,
}

impl SurfaceModelContext {
    pub fn plan_only() -> Self {
        Self {
            auto_setup: false,
            preference: SurfaceModelExecutionPreference::PlanOnly,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SurfaceModelExecutionPreference {
    ModelFirst,
    PlanOnly,
}

pub fn surface_execution_plan_value(plan: &SurfaceExecutionPlan) -> serde_json::Value {
    serde_json::to_value(plan).unwrap_or_else(|_| serde_json::json!({}))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::surface::operation::surface_operation_with_execution_plan;

    #[test]
    fn execution_plan_serializes_to_schema_extension() {
        let plan = SurfaceExecutionPlan {
            operation: OperationId::new("demo.run"),
            mode: SurfaceExecutionMode::PlannedJob,
            side_effects: vec![SurfaceSideEffect::None],
            cancellable: true,
            progress_unit: Some("items".to_string()),
            expected_artifacts: vec![SurfaceArtifactExpectation {
                id: "report".to_string(),
                kind: "json".to_string(),
                media_type: "application/json".to_string(),
                required: true,
                description: Some("Structured report".to_string()),
            }],
            requirements: vec![RuntimeRequirement {
                name: "runtime-core".to_string(),
                description: Some("Pure Rust planner".to_string()),
                required: true,
            }],
            max_recommended_input_bytes: Some(1024),
        };

        let operation = surface_operation_with_execution_plan(
            "demo.run",
            "Run demo",
            "Build a deterministic demo plan",
            serde_json::json!({"items": [1]}),
            plan,
        );

        assert_eq!(
            operation.input_schema["xExecutionPlan"]["mode"],
            serde_json::json!("plannedJob")
        );
        assert_eq!(
            operation.output_schema["xExecutionPlan"]["expectedArtifacts"][0]["id"],
            serde_json::json!("report")
        );
        assert_eq!(
            operation.input_schema["xExecutionPlan"]["sideEffects"],
            serde_json::json!(["none"])
        );
    }

    #[test]
    fn runtime_context_serializes_and_tracks_no_side_effect_defaults() {
        let context = SurfaceRuntimeContext::no_side_effects(SurfaceRuntimeKind::Wasm);
        assert!(!context.side_effects.allow_reads);
        assert!(!context.side_effects.allow_writes);
        assert!(!context.side_effects.allow_network);
        assert_eq!(
            context.model.preference,
            SurfaceModelExecutionPreference::PlanOnly
        );
        assert!(!context.allows_model_auto_setup());

        let value = serde_json::to_value(&context).expect("serialize context");
        assert_eq!(value["runtime"], "wasm");
        assert_eq!(value["sideEffects"]["allowWrites"], false);
        assert_eq!(value["storage"]["modelRoot"], serde_json::Value::Null);

        let round_trip: SurfaceRuntimeContext =
            serde_json::from_value(value).expect("deserialize context");
        assert_eq!(round_trip, context);
    }
}
