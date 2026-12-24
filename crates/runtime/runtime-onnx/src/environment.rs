//! Every process environment variable this crate reads. The README lists them for operators.

use std::path::PathBuf;

use crate::error::{OnnxRuntimeError, Result};

/// `1` prints load stages to stderr and enables the diagnostic-only settings.
const LOAD_DIAGNOSTICS: &str = "ONNX_RUNTIME_LOAD_DIAGNOSTICS";
/// How the model reaches the runtime: `file` (default) or `memory`.
const LOAD_MODE: &str = "ONNX_RUNTIME_LOAD_MODE";
/// `1` stops idle worker threads from spinning.
const DISABLE_SPINNING: &str = "ONNX_RUNTIME_DISABLE_SPINNING";
/// Runtime log severity. Diagnostic only.
const LOG_LEVEL: &str = "ONNX_RUNTIME_LOG_LEVEL";
/// Runtime log verbosity. Diagnostic only.
const LOG_VERBOSITY: &str = "ONNX_RUNTIME_LOG_VERBOSITY";
/// Where the runtime writes the optimized graph. Diagnostic only.
const OPTIMIZED_MODEL_PATH: &str = "ONNX_RUNTIME_OPTIMIZED_MODEL_PATH";
/// The ONNX Runtime shared library.
#[cfg(feature = "onnxruntime")]
const DYLIB_PATH: &str = "ORT_DYLIB_PATH";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnnxRuntimeLoadMode {
    File,
    Memory,
}

impl OnnxRuntimeLoadMode {
    #[cfg_attr(not(feature = "onnxruntime"), allow(dead_code))]
    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Memory => "memory",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct SessionLoadDiagnostics {
    pub(crate) enabled: bool,
    pub(crate) load_mode: OnnxRuntimeLoadMode,
    pub(crate) disable_spinning: bool,
    pub(crate) optimized_model_path: Option<PathBuf>,
    #[cfg(feature = "onnxruntime")]
    pub(crate) log_level: Option<ort::logging::LogLevel>,
    #[cfg(not(feature = "onnxruntime"))]
    pub(crate) log_level: Option<()>,
    pub(crate) log_verbosity: Option<i32>,
}

impl SessionLoadDiagnostics {
    pub(crate) fn from_env() -> Result<Self> {
        let enabled = session_load_diagnostics_enabled();
        Self::from_env_values(
            enabled,
            std::env::var(LOAD_MODE).ok(),
            std::env::var(LOG_LEVEL).ok(),
            std::env::var(LOG_VERBOSITY).ok(),
            std::env::var(DISABLE_SPINNING).ok(),
            std::env::var_os(OPTIMIZED_MODEL_PATH).map(PathBuf::from),
        )
    }

    fn from_env_values(
        enabled: bool,
        load_mode: Option<String>,
        log_level: Option<String>,
        log_verbosity: Option<String>,
        disable_spinning: Option<String>,
        optimized_model_path: Option<PathBuf>,
    ) -> Result<Self> {
        let load_mode = parse_load_mode(load_mode.as_deref())?;
        let disable_spinning = disable_spinning.as_deref() == Some("1");
        let optimized_model_path = if enabled { optimized_model_path } else { None };
        Ok(Self {
            enabled,
            load_mode,
            disable_spinning,
            optimized_model_path,
            log_level: parse_diagnostic_log_level(enabled, log_level.as_deref())?,
            log_verbosity: parse_diagnostic_log_verbosity(enabled, log_verbosity.as_deref())?,
        })
    }
}

fn session_load_diagnostics_enabled() -> bool {
    std::env::var(LOAD_DIAGNOSTICS).as_deref() == Ok("1")
}

fn parse_load_mode(value: Option<&str>) -> Result<OnnxRuntimeLoadMode> {
    match value.unwrap_or("file") {
        "file" => Ok(OnnxRuntimeLoadMode::File),
        "memory" => Ok(OnnxRuntimeLoadMode::Memory),
        other => Err(OnnxRuntimeError::InvalidArgument(format!(
            "{LOAD_MODE} must be `file` or `memory`, got `{other}`"
        ))),
    }
}

#[cfg(feature = "onnxruntime")]
fn parse_diagnostic_log_level(
    enabled: bool,
    value: Option<&str>,
) -> Result<Option<ort::logging::LogLevel>> {
    if !enabled {
        return Ok(None);
    }
    let level = match value.unwrap_or("verbose") {
        "verbose" => ort::logging::LogLevel::Verbose,
        "info" => ort::logging::LogLevel::Info,
        "warning" => ort::logging::LogLevel::Warning,
        "error" => ort::logging::LogLevel::Error,
        "fatal" => ort::logging::LogLevel::Fatal,
        other => {
            return Err(invalid_log_level(other));
        }
    };
    Ok(Some(level))
}

#[cfg(not(feature = "onnxruntime"))]
fn parse_diagnostic_log_level(enabled: bool, value: Option<&str>) -> Result<Option<()>> {
    if !enabled {
        return Ok(None);
    }
    match value.unwrap_or("verbose") {
        "verbose" | "info" | "warning" | "error" | "fatal" => Ok(Some(())),
        other => Err(invalid_log_level(other)),
    }
}

fn invalid_log_level(value: &str) -> OnnxRuntimeError {
    OnnxRuntimeError::InvalidArgument(format!(
        "{LOG_LEVEL} must be verbose, info, warning, error, or fatal; got `{value}`"
    ))
}

fn parse_diagnostic_log_verbosity(enabled: bool, value: Option<&str>) -> Result<Option<i32>> {
    if !enabled {
        return Ok(None);
    }
    let value = value.unwrap_or("4").parse::<i32>().map_err(|error| {
        OnnxRuntimeError::InvalidArgument(format!("{LOG_VERBOSITY} must be an integer: {error}"))
    })?;
    Ok(Some(value))
}

/// `ORT_DYLIB_PATH`, else the platform's ONNX Runtime library name on the loader path.
#[cfg(feature = "onnxruntime")]
pub(crate) fn onnx_runtime_library_path() -> PathBuf {
    match std::env::var_os(DYLIB_PATH) {
        Some(path) if !path.is_empty() => path.into(),
        _ => PathBuf::from(if cfg!(target_os = "windows") {
            "onnxruntime.dll"
        } else if cfg!(target_vendor = "apple") {
            "libonnxruntime.dylib"
        } else {
            "libonnxruntime.so"
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::diagnostic_stage_line;

    #[test]
    fn diagnostics_env_defaults_are_silent_file_load() {
        let config =
            SessionLoadDiagnostics::from_env_values(false, None, None, None, None, None).unwrap();

        assert!(!config.enabled);
        assert_eq!(config.load_mode, OnnxRuntimeLoadMode::File);
        assert!(config.log_level.is_none());
        assert!(config.log_verbosity.is_none());
        assert_eq!(diagnostic_stage_line(false, "hidden"), None);
    }

    #[test]
    fn diagnostics_env_accepts_memory_load_mode() {
        let config = SessionLoadDiagnostics::from_env_values(
            true,
            Some("memory".to_string()),
            None,
            None,
            Some("1".to_string()),
            Some(PathBuf::from("/ignored/model.optimized.onnx")),
        )
        .unwrap();

        assert!(config.enabled);
        assert_eq!(config.load_mode, OnnxRuntimeLoadMode::Memory);
        assert!(config.disable_spinning);
        assert!(config.log_level.is_some());
        assert_eq!(config.log_verbosity, Some(4));
        assert!(config.optimized_model_path.is_some());
        assert_eq!(diagnostic_stage_line(true, "visible"), Some("visible"));
    }

    #[test]
    fn diagnostics_env_rejects_invalid_log_level() {
        let err = SessionLoadDiagnostics::from_env_values(
            true,
            None,
            Some("debug".to_string()),
            None,
            None,
            None,
        )
        .unwrap_err();

        assert!(matches!(err, OnnxRuntimeError::InvalidArgument(_)));
        assert!(err.to_string().contains("ONNX_RUNTIME_LOG_LEVEL"));
    }

    #[test]
    fn diagnostics_env_rejects_invalid_verbosity() {
        let err = SessionLoadDiagnostics::from_env_values(
            true,
            None,
            None,
            Some("loud".to_string()),
            None,
            None,
        )
        .unwrap_err();

        assert!(matches!(err, OnnxRuntimeError::InvalidArgument(_)));
        assert!(err.to_string().contains("ONNX_RUNTIME_LOG_VERBOSITY"));
    }
}
