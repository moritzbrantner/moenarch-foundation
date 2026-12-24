//! Descriptions of the operations a package exposes, and the builders for them.

use serde::{Deserialize, Serialize};

use crate::capabilities::RuntimeCapabilities;
use crate::ids::OperationId;
use crate::landscape;
use crate::surface::execution::{surface_execution_plan_value, SurfaceExecutionPlan};
use crate::surface::schema::{operation_category, surface_input_schema, surface_output_schema};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct OperationMetadata {
    pub id: OperationId,
    pub name: String,
    pub description: Option<String>,
    pub version: String,
    pub capabilities: RuntimeCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PackageSurface {
    pub library: String,
    pub version: String,
    pub operations: Vec<SurfaceOperation>,
    pub capabilities: RuntimeCapabilities,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceOperationCuration {
    pub role: SurfaceOperationRole,
    pub primary: bool,
    pub sort_order: u16,
}

impl SurfaceOperationCuration {
    pub fn workflow(sort_order: u16) -> Self {
        Self {
            role: SurfaceOperationRole::Workflow,
            primary: false,
            sort_order,
        }
    }

    pub fn debug(sort_order: u16) -> Self {
        Self {
            role: SurfaceOperationRole::Debug,
            primary: false,
            sort_order,
        }
    }

    pub fn support(sort_order: u16) -> Self {
        Self {
            role: SurfaceOperationRole::Support,
            primary: false,
            sort_order,
        }
    }

    pub fn primary(mut self) -> Self {
        self.primary = true;
        self
    }

    pub fn from_operation_id(operation_id: &str) -> Self {
        if operation_id == "describe" {
            Self::debug(900)
        } else {
            match operation_category(operation_id) {
                "debug" => Self::debug(900),
                "support" => Self::support(500),
                _ => Self::workflow(100),
            }
        }
    }

    fn legacy_category(&self) -> &'static str {
        self.role.legacy_category()
    }
}

impl Default for SurfaceOperationCuration {
    fn default() -> Self {
        Self::workflow(100)
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum SurfaceOperationRole {
    Workflow,
    Debug,
    Support,
}

impl SurfaceOperationRole {
    fn legacy_category(self) -> &'static str {
        match self {
            Self::Workflow => "workflow",
            Self::Debug => "debug",
            Self::Support => "support",
        }
    }

    fn from_legacy_category(value: &str) -> Option<Self> {
        match value {
            "workflow" => Some(Self::Workflow),
            "debug" => Some(Self::Debug),
            "support" => Some(Self::Support),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct SurfaceOperation {
    pub id: OperationId,
    pub name: String,
    pub description: Option<String>,
    #[serde(default)]
    pub curation: SurfaceOperationCuration,
    pub input_schema: serde_json::Value,
    pub output_schema: serde_json::Value,
    pub example_request: serde_json::Value,
    pub wasm_supported: bool,
    pub server_supported: bool,
}

/// Builds the standard package-surface operation metadata used by library
/// crates and transport adapters.
pub fn surface_operation(
    id: impl Into<String>,
    name: impl Into<String>,
    description: impl Into<String>,
    example_request: serde_json::Value,
) -> SurfaceOperation {
    let id = id.into();
    let curation = SurfaceOperationCuration::from_operation_id(&id);
    let mut operation = SurfaceOperation {
        id: OperationId::new(id.clone()),
        name: name.into(),
        description: Some(description.into()),
        input_schema: surface_input_schema(&id, &example_request),
        output_schema: surface_output_schema(&id),
        curation: curation.clone(),
        example_request,
        wasm_supported: true,
        server_supported: true,
    };
    set_surface_operation_curation(&mut operation, curation);
    operation
}

pub fn surface_operation_with_execution_plan(
    id: impl Into<String>,
    name: impl Into<String>,
    description: impl Into<String>,
    example_request: serde_json::Value,
    execution_plan: SurfaceExecutionPlan,
) -> SurfaceOperation {
    let mut operation = surface_operation(id, name, description, example_request);
    let execution_plan = surface_execution_plan_value(&execution_plan);
    insert_schema_extension(
        &mut operation.input_schema,
        "xExecutionPlan",
        execution_plan.clone(),
    );
    insert_schema_extension(
        &mut operation.output_schema,
        "xExecutionPlan",
        execution_plan,
    );
    operation
}

pub fn primary_workflow_operation(
    id: impl Into<String>,
    name: impl Into<String>,
    description: impl Into<String>,
    example_request: serde_json::Value,
    execution_plan: Option<SurfaceExecutionPlan>,
    lower_contracts: &[&str],
) -> SurfaceOperation {
    let mut operation = if let Some(plan) = execution_plan {
        surface_operation_with_execution_plan(id, name, description, example_request, plan)
    } else {
        surface_operation(id, name, description, example_request)
    };
    set_surface_operation_curation(
        &mut operation,
        SurfaceOperationCuration::workflow(0).primary(),
    );
    if !lower_contracts.is_empty() {
        let proof = serde_json::json!({
            "policy": "primary workflow proves compatibility with lower crate contracts",
            "crates": lower_contracts
        });
        insert_schema_extension(
            &mut operation.input_schema,
            "xLowerContractProof",
            proof.clone(),
        );
        insert_schema_extension(&mut operation.output_schema, "xLowerContractProof", proof);
    }
    operation
}

/// Adds a schema extension to both input and output schemas for an operation.
///
/// Runtime surfaces use `x*` schema fields for additive metadata such as
/// operation category, compatibility/deprecation state, or replacement hints.
pub fn add_surface_operation_schema_extension(
    operation: &mut SurfaceOperation,
    key: impl Into<String>,
    value: serde_json::Value,
) {
    let key = key.into();
    if key == "xOperationCategory" {
        if let Some(category) = value
            .as_str()
            .and_then(SurfaceOperationRole::from_legacy_category)
        {
            operation.curation.role = category;
        }
    }
    insert_schema_extension(&mut operation.input_schema, &key, value.clone());
    insert_schema_extension(&mut operation.output_schema, &key, value);
}

pub fn set_surface_operation_curation(
    operation: &mut SurfaceOperation,
    curation: SurfaceOperationCuration,
) {
    let category = serde_json::json!(curation.legacy_category());
    operation.curation = curation;
    insert_schema_extension(
        &mut operation.input_schema,
        "xOperationCategory",
        category.clone(),
    );
    insert_schema_extension(&mut operation.output_schema, "xOperationCategory", category);
}

pub fn landscape_operation_contract_value(
    contract: &landscape::LandscapeOperationContract,
) -> serde_json::Value {
    serde_json::to_value(contract).unwrap_or_else(|_| serde_json::json!({}))
}

pub fn surface_operation_with_landscape(
    id: impl Into<String>,
    name: impl Into<String>,
    description: impl Into<String>,
    example_request: serde_json::Value,
    contract: landscape::LandscapeOperationContract,
) -> SurfaceOperation {
    let mut operation = surface_operation(id, name, description, example_request);
    attach_landscape_contract(&mut operation, contract);
    operation
}

pub fn attach_landscape_contract(
    operation: &mut SurfaceOperation,
    contract: landscape::LandscapeOperationContract,
) {
    let landscape = landscape_operation_contract_value(&contract);
    insert_schema_extension(&mut operation.input_schema, "xLandscape", landscape.clone());
    insert_schema_extension(&mut operation.output_schema, "xLandscape", landscape);
}

fn insert_schema_extension(schema: &mut serde_json::Value, key: &str, value: serde_json::Value) {
    if let serde_json::Value::Object(object) = schema {
        object.insert(key.to_string(), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_surface_uses_camel_case_json() {
        let surface = PackageSurface {
            library: "demo-core".to_string(),
            version: "0.1.0".to_string(),
            capabilities: RuntimeCapabilities::pure_rust(),
            operations: vec![SurfaceOperation {
                id: OperationId::new("describe"),
                name: "Describe".to_string(),
                description: Some("Describe package surface".to_string()),
                curation: SurfaceOperationCuration::from_operation_id("describe"),
                input_schema: serde_json::json!({"type": "object"}),
                output_schema: serde_json::json!({"type": "object"}),
                example_request: serde_json::json!({}),
                wasm_supported: true,
                server_supported: true,
            }],
        };

        let json = serde_json::to_string(&surface).expect("serialize surface");

        assert!(json.contains("\"inputSchema\""));
        assert!(json.contains("\"curation\""));
        assert!(json.contains("\"exampleRequest\""));
        assert!(json.contains("\"wasmSupported\":true"));
    }

    #[test]
    fn surface_operation_curation_serializes_and_deserializes() {
        let operation = surface_operation(
            "demo.run",
            "Run demo",
            "Run a demo workflow",
            serde_json::json!({"text": "hello"}),
        );

        let value = serde_json::to_value(&operation).expect("serialize operation");
        assert_eq!(value["curation"]["role"], "workflow");
        assert_eq!(value["curation"]["primary"], false);
        assert_eq!(value["curation"]["sortOrder"], 100);

        let round_trip: SurfaceOperation =
            serde_json::from_value(value).expect("deserialize operation");
        assert_eq!(round_trip.curation, SurfaceOperationCuration::workflow(100));
    }

    #[test]
    fn surface_operation_deserializes_without_curation() {
        let json = serde_json::json!({
            "id": "describe",
            "name": "Describe",
            "description": "Describe package surface",
            "inputSchema": {"type": "object", "xOperationCategory": "debug"},
            "outputSchema": {"type": "object", "xOperationCategory": "debug"},
            "exampleRequest": {},
            "wasmSupported": true,
            "serverSupported": true
        });

        let operation: SurfaceOperation =
            serde_json::from_value(json).expect("deserialize old operation JSON");

        assert_eq!(operation.id.as_str(), "describe");
        assert_eq!(operation.curation, SurfaceOperationCuration::default());
    }

    #[test]
    fn set_surface_operation_curation_syncs_legacy_schema_category() {
        let mut operation = surface_operation(
            "demo.inspect",
            "Inspect demo",
            "Inspect demo inputs",
            serde_json::json!({}),
        );

        set_surface_operation_curation(&mut operation, SurfaceOperationCuration::debug(750));

        assert_eq!(operation.curation, SurfaceOperationCuration::debug(750));
        assert_eq!(operation.input_schema["xOperationCategory"], "debug");
        assert_eq!(operation.output_schema["xOperationCategory"], "debug");
    }

    #[test]
    fn surface_operation_declares_release_contract_schema() {
        let operation = surface_operation(
            "demo.run",
            "Run demo",
            "Run a demo workflow",
            serde_json::json!({"text": "hello", "topK": 3}),
        );

        assert_eq!(operation.input_schema["additionalProperties"], false);
        assert_eq!(operation.input_schema["xOperationCategory"], "workflow");
        assert_eq!(operation.input_schema["xReleaseStability"], "stable");
        assert_eq!(
            operation.input_schema["required"],
            serde_json::json!(["text"])
        );
        assert_eq!(operation.input_schema["properties"]["topK"]["minimum"], 1);
        assert_eq!(operation.output_schema["required"][0], "operation");
    }

    #[test]
    fn surface_operation_schema_extension_updates_both_schemas() {
        let mut operation = surface_operation(
            "demo.compat",
            "Run compatibility demo",
            "Run a compatibility helper",
            serde_json::json!({"text": "hello"}),
        );

        add_surface_operation_schema_extension(
            &mut operation,
            "xReplacementOperation",
            serde_json::json!("demo.run"),
        );

        assert_eq!(operation.input_schema["xReplacementOperation"], "demo.run");
        assert_eq!(operation.output_schema["xReplacementOperation"], "demo.run");
    }

    #[test]
    fn primary_workflow_operation_attaches_strict_metadata_and_lower_contracts() {
        let operation = primary_workflow_operation(
            "demo.workflow",
            "Run workflow",
            "Runs the primary workflow.",
            serde_json::json!({"input": "value"}),
            None,
            &["moenarch-runtime-core", "moenarch-video-analysis-core"],
        );

        assert_eq!(
            operation.input_schema["additionalProperties"],
            serde_json::json!(false)
        );
        assert_eq!(operation.input_schema["xOperationCategory"], "workflow");
        assert_eq!(operation.input_schema["xReleaseStability"], "stable");
        assert_eq!(operation.input_schema["xContractPolicy"], "additiveOnly");
        assert_eq!(
            operation.input_schema["xErrorShape"]["code"],
            serde_json::json!("string")
        );
        assert_eq!(
            operation.input_schema["xLowerContractProof"]["crates"][1],
            "moenarch-video-analysis-core"
        );
    }

    #[test]
    fn landscape_contract_serializes_to_schema_extension() {
        let contract = landscape::LandscapeOperationContract::new(
            landscape::LandscapeFunction::new("demo.curated", "moenarch-runtime-core")
                .input(landscape::LandscapePort::new(
                    "request",
                    landscape::well_known::runtime_surface_request(),
                ))
                .output(landscape::LandscapePort::new(
                    "response",
                    landscape::well_known::runtime_surface_response(),
                )),
        );

        let operation = surface_operation_with_landscape(
            "demo.run",
            "Run demo",
            "Run a curated demo workflow",
            serde_json::json!({"request": {"operation": "demo.run", "input": {}}}),
            contract,
        );

        assert_eq!(operation.id.as_str(), "demo.run");
        assert_eq!(
            operation.example_request["request"]["operation"],
            "demo.run"
        );
        assert!(operation.wasm_supported);
        assert!(operation.server_supported);
        assert_eq!(
            operation.input_schema["xLandscape"]["function"]["id"],
            serde_json::json!("demo.curated")
        );
        assert_eq!(
            operation.input_schema["xLandscape"]["function"]["inputs"][0]["typeRef"]["id"],
            serde_json::json!("runtime.surfaceRequest")
        );
        assert_eq!(
            operation.output_schema["xLandscape"]["function"]["outputs"][0]["typeRef"]["rustType"],
            serde_json::json!("runtime_core::SurfaceResponse")
        );
    }

    #[test]
    fn landscape_contract_value_uses_camel_case_json() {
        let contract = landscape::LandscapeOperationContract::new(
            landscape::LandscapeFunction::new("demo.curated", "moenarch-runtime-core")
                .input(
                    landscape::LandscapePort::new(
                        "optionalRequest",
                        landscape::well_known::runtime_surface_request(),
                    )
                    .optional(),
                )
                .output(
                    landscape::LandscapePort::new(
                        "responses",
                        landscape::well_known::runtime_surface_response(),
                    )
                    .many(),
                ),
        );
        let value = landscape_operation_contract_value(&contract);

        assert_eq!(value["function"]["stability"], "stable");
        assert_eq!(
            value["function"]["inputs"][0]["typeRef"]["schemaRef"],
            serde_json::Value::Null
        );
        assert_eq!(value["function"]["inputs"][0]["required"], false);
        assert_eq!(value["function"]["inputs"][0]["cardinality"], "optional");
        assert_eq!(value["function"]["outputs"][0]["cardinality"], "many");
    }
}
