use lorecraft_core::{export::generate_export_text, reports, storage};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

const FORMATS: [&str; 5] = ["fountain", "json", "engine-json", "markdown", "txt"];

fn tools() -> Value {
    let path = json!({"type": "string", "description": "Path to a LoreCraft project"});
    let schema =
        |properties: Value, required: Value| json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false});
    json!([
        {
            "name": "lorecraft_validate",
            "description": "Validate a LoreCraft project and return diagnostics.",
            "inputSchema": schema(json!({"path": path}), json!(["path"])),
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "lorecraft_stats",
            "description": "Return statistics for a LoreCraft project.",
            "inputSchema": schema(json!({"path": path}), json!(["path"])),
            "annotations": {"readOnlyHint": true}
        },
        {
            "name": "lorecraft_export",
            "description": "Export a LoreCraft project as text in the response.",
            "inputSchema": schema(json!({"path": path, "format": {"type": "string", "enum": FORMATS}}), json!(["path", "format"])),
            "annotations": {"readOnlyHint": true}
        }
    ])
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PathArgs {
    path: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ExportArgs {
    path: String,
    format: String,
}

#[derive(Deserialize)]
struct CallParams {
    name: String,
    #[serde(default = "empty_object")]
    arguments: Value,
}

fn empty_object() -> Value {
    json!({})
}

fn call_tool(params: CallParams) -> Result<Value, String> {
    match params.name.as_str() {
        "lorecraft_validate" | "lorecraft_stats" => {
            let args: PathArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
            let project = storage::read_project(Path::new(&args.path))?;
            if params.name == "lorecraft_validate" {
                let diagnostics = project.validate();
                Ok(json!({"valid": diagnostics.is_empty(), "diagnostics": diagnostics}))
            } else {
                serde_json::to_value(reports::ProjectStats::from_project(&project)).map_err(|e| format!("Stats serialization failed: {e}"))
            }
        }
        "lorecraft_export" => {
            let args: ExportArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
            if !FORMATS.contains(&args.format.as_str()) {
                return Err(format!("Unsupported export format: {}", args.format));
            }
            let project = storage::read_project(Path::new(&args.path))?;
            let extension = if args.format == "markdown" { "md" } else { &args.format };
            let output = generate_export_text(&project, extension).ok_or("Export generation failed")?;
            Ok(json!({"text": output}))
        }
        _ => Err(format!("Unknown tool: {}", params.name)),
    }
}

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Handle one JSON-RPC message. Notifications produce no response.
pub fn handle_message(request: Value) -> Option<Value> {
    let Some(object) = request.as_object() else {
        return Some(error(Value::Null, -32600, "Invalid Request"));
    };
    let id = object.get("id").cloned().unwrap_or(Value::Null);
    if object.get("jsonrpc").and_then(Value::as_str) != Some("2.0")
        || object.get("method").and_then(Value::as_str).is_none()
        || !(id.is_null() || id.is_string() || id.is_number())
    {
        return Some(error(Value::Null, -32600, "Invalid Request"));
    }
    if !object.contains_key("id") {
        return None;
    }
    let method = object.get("method").and_then(Value::as_str).unwrap_or_default();
    let params = object.get("params").cloned().unwrap_or_else(empty_object);
    let result = match method {
        "initialize" => {
            let version = params.get("protocolVersion").and_then(Value::as_str);
            let Some(version) = version else {
                return Some(error(id, -32602, "Missing protocolVersion"));
            };
            let version = match version {
                "2024-11-05" | "2025-03-26" | "2025-06-18" => version,
                _ => "2025-06-18",
            };
            json!({
                "protocolVersion": version,
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "lorecraft-mcp", "version": env!("CARGO_PKG_VERSION")}
            })
        }
        "tools/list" => json!({"tools": tools()}),
        "tools/call" => {
            let params: CallParams = match serde_json::from_value(params) {
                Ok(params) => params,
                Err(_) => return Some(error(id, -32602, "Invalid tool call parameters")),
            };
            if !matches!(params.name.as_str(), "lorecraft_validate" | "lorecraft_stats" | "lorecraft_export") {
                return Some(error(id, -32602, "Unknown tool"));
            }
            match call_tool(params) {
                Ok(value) => json!({"content": [{"type": "text", "text": value.to_string()}], "isError": false}),
                Err(message) => json!({"content": [{"type": "text", "text": message}], "isError": true}),
            }
        }
        _ => return Some(error(id, -32601, "Method not found")),
    };
    Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
}

/// Parse and handle a single newline-delimited message.
pub fn handle_line(line: &str) -> Option<Value> {
    match serde_json::from_str(line) {
        Ok(request) => handle_message(request),
        Err(_) => Some(error(Value::Null, -32700, "Parse error")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn handles_parse_errors_and_notifications() {
        assert_eq!(handle_line("{").expect("parse error")["error"]["code"], -32700);
        assert!(handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#).is_none());
        assert_eq!(handle_line("[]").expect("invalid request")["error"]["code"], -32600);
    }

    #[test]
    fn negotiates_protocol_version() {
        let response = handle_message(json!({
            "jsonrpc": "2.0", "id": "init", "method": "initialize",
            "params": {"protocolVersion": "future"}
        }))
        .expect("initialize response");
        assert_eq!(response["id"], "init");
        assert_eq!(response["result"]["protocolVersion"], "2025-06-18");
    }
}
