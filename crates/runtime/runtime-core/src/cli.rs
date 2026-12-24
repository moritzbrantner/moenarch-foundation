//! Shared helpers for thin package-surface CLI adapters.

use std::fs;
use std::io::{self, Read};

use super::{
    ensure_structured_surface_value, OperationId, PackageSurface, SurfaceRequest, SurfaceResponse,
};

/// Static package metadata for one CLI adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CliAdapterMetadata {
    pub library_crate: &'static str,
    pub surface_kind: &'static str,
    pub library_import: &'static str,
    pub server_package: &'static str,
    pub app_package: &'static str,
    pub wasm_package: &'static str,
}

/// Builds the standard CLI adapter metadata payload.
pub fn package_metadata_json(metadata: CliAdapterMetadata, surface: PackageSurface) -> String {
    serde_json::json!({
        "package": format!("{}-cli", metadata.library_crate),
        "surface": metadata.surface_kind,
        "library": metadata.library_crate,
        "libraryImport": metadata.library_import,
        "serverPackage": metadata.server_package,
        "appPackage": metadata.app_package,
        "wasmPackage": metadata.wasm_package,
        "operations": surface.operations
    })
    .to_string()
}

/// Builds the standard CLI command schema payload.
pub fn command_schema_json() -> String {
    serde_json::json!({
        "commands": [
            {"name": "info", "description": "Print package and adapter metadata."},
            {"name": "schema", "description": "Print the CLI command schema."},
            {"name": "operations", "description": "Print library operations."},
            {"name": "run", "description": "Run one library-owned operation."}
        ]
    })
    .to_string()
}

/// Reads a JSON request from `--json`, `--file`, or stdin.
pub fn read_json_input(
    json: Option<String>,
    file: Option<String>,
) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
    let input = if let Some(json) = json {
        json
    } else if let Some(file) = file {
        fs::read_to_string(file)?
    } else {
        let mut buffer = String::new();
        io::stdin().read_to_string(&mut buffer)?;
        if buffer.trim().is_empty() {
            "{}".to_string()
        } else {
            buffer
        }
    };
    Ok(serde_json::from_str(&input)?)
}

/// Runs an operation through a library-owned surface and adds standard
/// package-surface value fields if an older surface omitted them.
pub fn run_wrapped_operation(
    operation: &str,
    input: serde_json::Value,
    runner: fn(SurfaceRequest) -> Result<SurfaceResponse, String>,
) -> Result<SurfaceResponse, String> {
    let mut response = runner(SurfaceRequest {
        operation: OperationId::new(operation),
        input,
    })?;
    let value = std::mem::take(&mut response.value);
    response.value = ensure_structured_surface_value(
        &response.operation,
        operation.to_string(),
        format!("Ran package-surface operation `{}`.", operation),
        value,
    );
    Ok(response)
}
