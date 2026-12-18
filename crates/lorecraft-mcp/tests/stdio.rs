use lorecraft_core::{graph::LoreCraftProject, storage};
use serde_json::{json, Value};
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Fixture(PathBuf);

impl Fixture {
    fn new() -> Self {
        static SEQUENCE: AtomicUsize = AtomicUsize::new(0);
        let path =
            std::env::temp_dir().join(format!("lorecraft-mcp-test-{}-{}.lorecraft", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed)));
        storage::save_project(&path, &LoreCraftProject::new_empty("Example")).expect("save fixture");
        Self(path)
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn exchange(requests: &[Value]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lorecraft-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start server");
    {
        let mut stdin = child.stdin.take().expect("stdin");
        for request in requests {
            writeln!(stdin, "{request}").expect("send request");
        }
    }
    let output = child.wait_with_output().expect("wait for server");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).expect("UTF-8 response").lines().map(|line| serde_json::from_str(line).expect("JSON response")).collect()
}

fn request(id: usize, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn content(response: &Value) -> Value {
    let text = response["result"]["content"][0]["text"].as_str().expect("text content");
    serde_json::from_str(text).expect("JSON content")
}

#[test]
fn initializes_lists_and_calls_all_tools() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let mut requests = vec![
        request(1, "initialize", json!({"protocolVersion": "2025-06-18"})),
        json!({"jsonrpc": "2.0", "method": "notifications/initialized"}),
        request(2, "tools/list", json!({})),
        request(3, "tools/call", json!({"name": "lorecraft_validate", "arguments": {"path": path}})),
        request(4, "tools/call", json!({"name": "lorecraft_stats", "arguments": {"path": path}})),
    ];
    for (index, format) in ["fountain", "json", "engine-json", "markdown", "txt"].iter().enumerate() {
        requests.push(request(5 + index, "tools/call", json!({"name": "lorecraft_export", "arguments": {"path": path, "format": format}})));
    }
    let responses = exchange(&requests);
    assert_eq!(responses.len(), requests.len() - 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-06-18");
    let tools = responses[1]["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 3);
    for (tool, name) in tools.iter().zip(["lorecraft_validate", "lorecraft_stats", "lorecraft_export"]) {
        assert_eq!(tool["name"], name);
        assert_eq!(tool["annotations"]["readOnlyHint"], true);
    }
    assert_eq!(content(&responses[2])["valid"], true);
    assert!(content(&responses[2])["diagnostics"].is_array());
    assert!(content(&responses[3])["word_count"].is_number());
    for response in &responses[4..] {
        assert_eq!(response["result"]["isError"], false);
        assert!(!content(response)["text"].as_str().expect("export text").is_empty());
    }
}

#[test]
fn reports_errors_without_stopping_the_stream() {
    let responses = exchange(&[
        request(1, "missing", json!({})),
        request(2, "tools/call", json!({"name": "unknown"})),
        request(3, "tools/call", json!({"name": "lorecraft_export", "arguments": {"path": "unused", "format": "bad"}})),
        request(4, "tools/call", json!({"name": "lorecraft_stats", "arguments": {}})),
        request(5, "tools/list", json!({})),
    ]);
    assert_eq!(responses[0]["error"]["code"], -32601);
    assert_eq!(responses[1]["error"]["code"], -32602);
    assert_eq!(responses[2]["result"]["isError"], true);
    assert_eq!(responses[3]["result"]["isError"], true);
    assert!(responses[4]["result"]["tools"].is_array());
}
