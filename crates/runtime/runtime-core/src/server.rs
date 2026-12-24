//! Shared helpers for local package-surface HTTP adapters.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use super::{
    parse_surface_error, Diagnostic, DiagnosticSeverity, OperationId, PackageSurface,
    SurfaceRequest, SurfaceResponse,
};

/// Static package metadata for one server adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServerAdapterMetadata {
    pub library_crate: &'static str,
    pub surface_kind: &'static str,
    pub library_import: &'static str,
    pub cli_package: &'static str,
    pub app_package: &'static str,
    pub wasm_package: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HttpResponse {
    pub status_code: u16,
    pub reason: &'static str,
    pub content_type: &'static str,
    pub body: String,
}

/// Serves the standard local package-surface HTTP API.
pub fn serve(
    addr: &str,
    metadata: ServerAdapterMetadata,
    surface_provider: fn() -> PackageSurface,
    runner: fn(SurfaceRequest) -> Result<SurfaceResponse, String>,
) -> io::Result<()> {
    serve_connections(
        TcpListener::bind(addr)?,
        READ_TIMEOUT,
        metadata,
        surface_provider,
        runner,
    )
}

/// Connections are served one at a time, so a silent client must not hold
/// the server longer than this.
const READ_TIMEOUT: Duration = Duration::from_secs(10);

fn serve_connections(
    listener: TcpListener,
    read_timeout: Duration,
    metadata: ServerAdapterMetadata,
    surface_provider: fn() -> PackageSurface,
    runner: fn(SurfaceRequest) -> Result<SurfaceResponse, String>,
) -> io::Result<()> {
    for stream in listener.incoming() {
        let stream = match stream {
            Ok(stream) => stream,
            Err(error) if error.kind() == io::ErrorKind::ConnectionAborted => continue,
            Err(error) => return Err(error),
        };
        // A connection failure concerns one client, not the server.
        let served = stream
            .set_read_timeout(Some(read_timeout))
            .and_then(|()| handle_stream(stream, metadata, surface_provider, runner));
        if let Err(error) = served {
            eprintln!("dropped connection: {error}");
        }
    }
    Ok(())
}

/// Returns the standard response for one HTTP request.
pub fn response_for(
    method: &str,
    path: &str,
    body: &str,
    metadata: ServerAdapterMetadata,
    surface_provider: fn() -> PackageSurface,
    runner: fn(SurfaceRequest) -> Result<SurfaceResponse, String>,
) -> HttpResponse {
    match (method, path) {
        ("OPTIONS", _) => HttpResponse {
            status_code: 204,
            reason: "No Content",
            content_type: "application/json",
            body: String::new(),
        },
        ("GET", "/health") => json_response(
            200,
            "OK",
            serde_json::json!({
                "ok": true,
                "package": format!("{}-server", metadata.library_crate),
                "library": metadata.library_crate
            }),
        ),
        ("GET", "/api/package") => json_response(
            200,
            "OK",
            package_metadata_value(metadata, surface_provider()),
        ),
        ("GET", "/api/schema") => {
            json_response(200, "OK", schema_value(metadata, surface_provider()))
        }
        ("GET", "/api/operations") => {
            json_response(200, "OK", serde_json::json!(surface_provider().operations))
        }
        ("POST", "/api/run") => run_response(body, metadata, runner),
        ("POST", path) if path.starts_with("/api/") => {
            let operation = path.trim_start_matches("/api/");
            run_request(
                SurfaceRequest {
                    operation: OperationId::new(operation),
                    input: parse_json_or_empty(body),
                },
                metadata,
                runner,
            )
        }
        _ => json_response(
            404,
            "Not Found",
            serde_json::json!({
                "error": "not found",
                "path": path
            }),
        ),
    }
}

/// Builds the standard server adapter metadata payload.
pub fn package_metadata_json(metadata: ServerAdapterMetadata, surface: PackageSurface) -> String {
    package_metadata_value(metadata, surface).to_string()
}

fn package_metadata_value(
    metadata: ServerAdapterMetadata,
    surface: PackageSurface,
) -> serde_json::Value {
    serde_json::json!({
        "package": format!("{}-server", metadata.library_crate),
        "surface": metadata.surface_kind,
        "library": metadata.library_crate,
        "libraryImport": metadata.library_import,
        "cliPackage": metadata.cli_package,
        "appPackage": metadata.app_package,
        "wasmPackage": metadata.wasm_package,
        "endpoints": [
            "GET /health",
            "GET /api/package",
            "GET /api/schema",
            "GET /api/operations",
            "POST /api/run",
            "POST /api/<operation-id>"
        ],
        "runtimeMetadata": {
            "candleDevice": serde_json::Value::Null
        },
        "operations": surface.operations
    })
}

fn schema_value(metadata: ServerAdapterMetadata, surface: PackageSurface) -> serde_json::Value {
    let operations = surface
        .operations
        .into_iter()
        .map(|operation| {
            let path = format!("/api/{}", operation.id.as_str());
            (
                path,
                serde_json::json!({
                    "post": {
                        "summary": operation.name,
                        "description": operation.description,
                        "requestBody": operation.input_schema,
                        "responses": {"200": operation.output_schema}
                    }
                }),
            )
        })
        .collect::<serde_json::Map<_, _>>();

    serde_json::json!({
        "openapi": "3.1.0",
        "info": {
            "title": format!("{} API", metadata.library_crate),
            "version": env!("CARGO_PKG_VERSION")
        },
        "paths": operations
    })
}

fn run_response(
    body: &str,
    metadata: ServerAdapterMetadata,
    runner: fn(SurfaceRequest) -> Result<SurfaceResponse, String>,
) -> HttpResponse {
    let payload = match serde_json::from_str::<serde_json::Value>(body) {
        Ok(value) => value,
        Err(error) => {
            return diagnostic_response(
                400,
                "Bad Request",
                "invalid_request",
                &format!("invalid JSON: {error}"),
                metadata,
            );
        }
    };
    let operation = payload
        .get("operation")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("describe")
        .to_string();
    let input = payload
        .get("input")
        .cloned()
        .unwrap_or_else(|| payload.clone());
    run_request(
        SurfaceRequest {
            operation: OperationId::new(operation),
            input,
        },
        metadata,
        runner,
    )
}

fn run_request(
    request: SurfaceRequest,
    metadata: ServerAdapterMetadata,
    runner: fn(SurfaceRequest) -> Result<SurfaceResponse, String>,
) -> HttpResponse {
    match runner(request) {
        Ok(response) => json_response(200, "OK", serde_json::json!(response)),
        Err(error) => diagnostic_response(400, "Bad Request", "operation_failed", &error, metadata),
    }
}

fn diagnostic_response(
    status_code: u16,
    reason: &'static str,
    code: &str,
    message: &str,
    metadata: ServerAdapterMetadata,
) -> HttpResponse {
    let parsed = parse_surface_error(message);
    let diagnostic_code = parsed
        .as_ref()
        .map(|error| error.code.as_str())
        .unwrap_or(code);
    let diagnostic_message = parsed
        .as_ref()
        .map(|error| error.message.as_str())
        .unwrap_or(message);
    let details = parsed
        .as_ref()
        .map(|error| error.details.clone())
        .unwrap_or_else(|| serde_json::json!({}));
    json_response(
        status_code,
        reason,
        serde_json::json!({
            "diagnostics": [Diagnostic {
                severity: DiagnosticSeverity::Error,
                code: diagnostic_code.into(),
                message: diagnostic_message.to_string(),
                source: Some(format!("{}-server", metadata.library_crate)),
                help: None,
            }],
            "error": {
                "code": diagnostic_code,
                "message": diagnostic_message,
                "details": details
            }
        }),
    )
}

fn parse_json_or_empty(body: &str) -> serde_json::Value {
    if body.trim().is_empty() {
        serde_json::json!({})
    } else {
        serde_json::from_str(body).unwrap_or_else(|_| serde_json::json!({"raw": body}))
    }
}

fn handle_stream(
    mut stream: TcpStream,
    metadata: ServerAdapterMetadata,
    surface_provider: fn() -> PackageSurface,
    runner: fn(SurfaceRequest) -> Result<SurfaceResponse, String>,
) -> io::Result<()> {
    let mut reader = BufReader::new(stream.try_clone()?);
    let mut request_line = String::new();
    reader.read_line(&mut request_line)?;

    let mut content_length = 0u64;
    loop {
        let mut header = String::new();
        reader.read_line(&mut header)?;
        let trimmed = header.trim_end();
        if trimmed.is_empty() {
            break;
        }
        if let Some((name, value)) = trimmed.split_once(':') {
            if name.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
        }
    }

    // Grow with the received bytes; the declared length is client-controlled.
    let mut body = Vec::new();
    reader.take(content_length).read_to_end(&mut body)?;
    if (body.len() as u64) < content_length {
        return Err(io::ErrorKind::UnexpectedEof.into());
    }
    let body = String::from_utf8_lossy(&body);

    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET");
    let path = parts.next().unwrap_or("/");
    let response = response_for(method, path, &body, metadata, surface_provider, runner);
    write_response(&mut stream, response)
}

fn json_response(status_code: u16, reason: &'static str, value: serde_json::Value) -> HttpResponse {
    HttpResponse {
        status_code,
        reason,
        content_type: "application/json",
        body: value.to_string(),
    }
}

fn write_response(stream: &mut TcpStream, response: HttpResponse) -> io::Result<()> {
    write!(
        stream,
        "HTTP/1.1 {} {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Headers: content-type\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nConnection: close\r\n\r\n{}",
        response.status_code,
        response.reason,
        response.content_type,
        response.body.len(),
        response.body
    )
}

#[cfg(test)]
mod tests {
    use std::net::Shutdown;

    use super::*;
    use crate::RuntimeCapabilities;

    const METADATA: ServerAdapterMetadata = ServerAdapterMetadata {
        library_crate: "demo",
        surface_kind: "server",
        library_import: "demo",
        cli_package: "demo-cli",
        app_package: "demo-app",
        wasm_package: "demo-wasm",
    };

    fn surface() -> PackageSurface {
        PackageSurface {
            library: "demo".to_string(),
            version: "0.1.0".to_string(),
            capabilities: RuntimeCapabilities::pure_rust(),
            operations: Vec::new(),
        }
    }

    fn exchange(addr: std::net::SocketAddr, request: &[u8]) -> io::Result<String> {
        let mut stream = TcpStream::connect(addr)?;
        stream.set_read_timeout(Some(Duration::from_secs(5)))?;
        stream.write_all(request)?;
        stream.shutdown(Shutdown::Write)?;
        let mut response = String::new();
        stream.read_to_string(&mut response)?;
        Ok(response)
    }

    fn start(read_timeout: Duration) -> std::net::SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        std::thread::spawn(move || {
            serve_connections(listener, read_timeout, METADATA, surface, |_| {
                Err("unused".to_string())
            })
        });
        addr
    }

    #[test]
    fn silent_client_does_not_block_other_clients() {
        let addr = start(Duration::from_millis(50));
        let _silent = TcpStream::connect(addr).unwrap();

        let health = exchange(addr, b"GET /health HTTP/1.1\r\n\r\n").unwrap();
        assert!(health.starts_with("HTTP/1.1 200 OK"), "{health:?}");
    }

    #[test]
    fn faulty_clients_do_not_stop_the_server() {
        for faulty in [
            &b"POST /api/run HTTP/1.1\r\nContent-Length: 10\r\n\r\n{}"[..],
            &b"POST /api/run HTTP/1.1\r\nContent-Length: 18446744073709551615\r\n\r\n{}"[..],
            &b"GET /health HTTP/1.1\r\nX-Name: \xff\r\n\r\n"[..],
        ] {
            let addr = start(READ_TIMEOUT);

            // The faulty exchange itself may be answered or dropped.
            let _ = exchange(addr, faulty);

            let request = String::from_utf8_lossy(faulty);
            let health = exchange(addr, b"GET /health HTTP/1.1\r\n\r\n")
                .unwrap_or_else(|error| panic!("server died after {request:?}: {error}"));
            assert!(
                health.starts_with("HTTP/1.1 200 OK"),
                "server died after {request:?}: {health:?}"
            );
        }
    }
}
