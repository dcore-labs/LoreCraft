use lorecraft_core::{
    characters::Character,
    graph::{DialogueLine, LoreCraftProject, NodeKind},
    storage,
};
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

fn exchange_with_mode(requests: &[Value], args: &[&str]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_lorecraft-mcp"))
        .args(args)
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

fn exchange(requests: &[Value]) -> Vec<Value> {
    exchange_with_mode(requests, &[])
}

fn request(id: usize, method: &str, params: Value) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params})
}

fn content(response: &Value) -> Value {
    let text = response["result"]["content"][0]["text"].as_str().expect("text content");
    serde_json::from_str(text).expect("JSON content")
}

fn tool_names(response: &Value) -> Vec<String> {
    response["result"]["tools"].as_array().expect("tools").iter().map(|tool| tool["name"].as_str().expect("tool name").to_string()).collect()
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
    let responses = exchange_with_mode(&requests, &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")]);
    assert_eq!(responses.len(), requests.len() - 1);
    assert_eq!(responses[0]["result"]["protocolVersion"], "2025-06-18");
    let tools = responses[1]["result"]["tools"].as_array().expect("tools");
    assert_eq!(tools.len(), 10);
    let expected = [
        ("lorecraft_validate", true, false, true),
        ("lorecraft_stats", true, false, true),
        ("lorecraft_export", true, false, true),
        ("lorecraft_list_nodes", true, false, true),
        ("lorecraft_get_node", true, false, true),
        ("lorecraft_list_characters", true, false, true),
        ("lorecraft_add_comment", false, false, false),
        ("lorecraft_create_node", false, false, false),
        ("lorecraft_update_node", false, false, true),
        ("lorecraft_delete_node", false, true, false),
    ];
    for (tool, (name, read_only, destructive, idempotent)) in tools.iter().zip(expected) {
        assert_eq!(tool["name"], name);
        assert_eq!(tool["annotations"]["readOnlyHint"], read_only);
        assert_eq!(tool["annotations"]["destructiveHint"], destructive);
        assert_eq!(tool["annotations"]["idempotentHint"], idempotent);
    }
    let characters_tool = tools.iter().find(|tool| tool["name"] == "lorecraft_list_characters").expect("list_characters tool");
    let properties = characters_tool["inputSchema"]["properties"].as_object().expect("properties");
    assert!(properties.contains_key("path"));
    assert_eq!(properties["path"]["type"], "string");
    let required = characters_tool["inputSchema"]["required"].as_array().expect("required");
    assert_eq!(required, &vec![Value::String("path".to_string())]);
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

#[test]
fn creates_lists_gets_updates_and_deletes_a_node() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    // Create a new scene as child of the initial scene (id 2)
    let create_resp = exchange_with_mode(
        &[request(
            1,
            "tools/call",
            json!({
                "name": "lorecraft_create_node",
                "arguments": {"path": path, "kind": "Scene", "title": "New Scene", "body": "Hello world", "parent_id": 2}
            }),
        )],
        &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    )[0]
    .clone();
    assert_eq!(create_resp["result"]["isError"], false, "{create_resp}");
    let node_id = content(&create_resp)["node_id"].as_u64().expect("node_id is u64");

    let responses = exchange_with_mode(
        &[
            request(2, "tools/call", json!({"name": "lorecraft_list_nodes", "arguments": {"path": path}})),
            request(3, "tools/call", json!({"name": "lorecraft_get_node", "arguments": {"path": path, "node_id": node_id}})),
            request(
                4,
                "tools/call",
                json!({
                    "name": "lorecraft_update_node",
                    "arguments": {"path": path, "node_id": node_id, "title": "Renamed Scene", "body": "Updated body"}
                }),
            ),
            request(5, "tools/call", json!({"name": "lorecraft_get_node", "arguments": {"path": path, "node_id": node_id}})),
            request(6, "tools/call", json!({"name": "lorecraft_delete_node", "arguments": {"path": path, "node_id": node_id}})),
            request(7, "tools/call", json!({"name": "lorecraft_list_nodes", "arguments": {"path": path}})),
        ],
        &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    );
    for response in &responses {
        assert_eq!(response["result"]["isError"], false, "{response}");
    }
    let listed = content(&responses[0])["nodes"].as_array().expect("nodes").clone();
    assert!(listed.iter().any(|node| node["id"] == node_id && node["title"] == "New Scene"));
    let created = content(&responses[1]);
    assert_eq!(created["title"], "New Scene");
    assert_eq!(created["content"], "Hello world");
    assert_eq!(content(&responses[2])["success"], true);
    let updated = content(&responses[3]);
    assert_eq!(updated["title"], "Renamed Scene");
    assert_eq!(updated["content"], "Updated body");
    assert_eq!(content(&responses[4])["success"], true);
    let after_delete = content(&responses[5])["nodes"].as_array().expect("nodes").clone();
    assert!(!after_delete.iter().any(|node| node["id"] == node_id));
}

#[test]
fn reports_clean_tool_errors_for_invalid_requests() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange_with_mode(
        &[
            request(1, "tools/call", json!({"name": "lorecraft_list_nodes", "arguments": {"path": "missing-file.lorecraft"}})),
            request(2, "tools/call", json!({"name": "lorecraft_get_node", "arguments": {"path": path, "node_id": 999}})),
            request(3, "tools/call", json!({"name": "lorecraft_create_node", "arguments": {"path": path, "kind": "Bogus", "title": "Bad"}})),
            request(4, "tools/call", json!({"name": "lorecraft_delete_node", "arguments": {"path": path, "node_id": 999}})),
        ],
        &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    );
    for response in &responses {
        assert_eq!(response["result"]["isError"], true, "{response}");
        assert!(!response["result"]["content"][0]["text"].as_str().expect("error text").is_empty());
    }
    assert!(responses[0]["result"]["content"][0]["text"].as_str().expect("error").contains("Project read failed"));
    assert!(responses[1]["result"]["content"][0]["text"].as_str().expect("error").contains("999"));
    assert!(responses[2]["result"]["content"][0]["text"].as_str().expect("error").contains("Invalid node kind"));
}

#[test]
fn read_only_mode_lists_and_allows_only_read_tools() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange_with_mode(
        &[
            request(1, "tools/list", json!({})),
            request(2, "tools/call", json!({"name": "lorecraft_validate", "arguments": {"path": path}})),
            request(3, "tools/call", json!({"name": "lorecraft_add_comment", "arguments": {"file": path, "parent_id": 2, "body": "Note"}})),
            request(4, "tools/call", json!({"name": "lorecraft_create_node", "arguments": {"path": path, "kind": "Scene", "title": "New Scene"}})),
        ],
        &["--mode", "read-only"],
    );
    let names = tool_names(&responses[0]);
    assert_eq!(
        names,
        vec!["lorecraft_validate", "lorecraft_stats", "lorecraft_export", "lorecraft_list_nodes", "lorecraft_get_node", "lorecraft_list_characters"]
    );
    assert_eq!(responses[1]["result"]["isError"], false, "{}", responses[1]);
    for response in &responses[2..] {
        let message = response["error"]["message"].as_str().expect("mode error message");
        assert!(message.contains("read-only"), "{message}");
    }
}

#[test]
fn comment_only_mode_adds_persisted_comment_and_rejects_mutations() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange_with_mode(
        &[
            request(1, "tools/list", json!({})),
            request(
                2,
                "tools/call",
                json!({
                    "name": "lorecraft_add_comment",
                    "arguments": {"file": path, "parent_id": 2, "body": "Please revise", "author": "Reviewer"}
                }),
            ),
            request(3, "tools/call", json!({"name": "lorecraft_update_node", "arguments": {"path": path, "node_id": 2, "title": "Nope"}})),
            request(4, "tools/call", json!({"name": "lorecraft_delete_node", "arguments": {"path": path, "node_id": 2}})),
        ],
        &["--mode", "comment-only", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    );
    let names = tool_names(&responses[0]);
    assert_eq!(names.len(), 7);
    assert!(names.contains(&"lorecraft_add_comment".to_string()));
    assert!(names.contains(&"lorecraft_list_characters".to_string()));
    assert!(!names.contains(&"lorecraft_update_node".to_string()));
    assert_eq!(responses[1]["result"]["isError"], false, "{}", responses[1]);
    let created = content(&responses[1]);
    let comment_id = created["id"].as_u64().expect("comment id");
    assert_eq!(created["parent_id"], 2);
    assert_eq!(created["author"], "Reviewer");
    assert!(created["title"].is_string());
    for response in &responses[2..] {
        let message = response["error"]["message"].as_str().expect("mode error message");
        assert!(message.contains("comment-only"), "{message}");
    }

    let project = storage::read_project(&fixture.0).expect("read persisted project");
    let comment = project.node(comment_id).expect("persisted comment node");
    assert_eq!(comment.kind, lorecraft_core::graph::NodeKind::Comment);
    assert_eq!(comment.content, "Please revise");
    assert_eq!(comment.comment_author.as_deref(), Some("Reviewer"));
    assert_eq!(comment.comment_created_at.as_deref().map(str::len), Some(10));
    assert_eq!(project.parent_of(comment_id), Some(2));
}

#[test]
fn add_comment_reports_missing_file_and_parent_errors() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange_with_mode(
        &[
            request(1, "tools/call", json!({"name": "lorecraft_add_comment", "arguments": {"parent_id": 2, "body": "Note"}})),
            request(
                2,
                "tools/call",
                json!({"name": "lorecraft_add_comment", "arguments": {"file": "missing.lorecraft", "parent_id": 2, "body": "Note"}}),
            ),
            request(3, "tools/call", json!({"name": "lorecraft_add_comment", "arguments": {"file": path, "parent_id": 999, "body": "Note"}})),
        ],
        &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    );
    for response in &responses {
        assert_eq!(response["result"]["isError"], true, "{response}");
    }
    let missing_path_error = responses[0]["result"]["content"][0]["text"].as_str().expect("error");
    assert!(missing_path_error.contains("path"), "{missing_path_error}");
    assert!(missing_path_error.contains("file"), "{missing_path_error}");
    assert!(responses[1]["result"]["content"][0]["text"].as_str().expect("error").contains("Project read failed"));
    assert!(responses[2]["result"]["content"][0]["text"].as_str().expect("error").contains("999"));
}

#[test]
fn add_comment_accepts_path_and_legacy_file_fallback() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange_with_mode(
        &[
            request(1, "tools/call", json!({"name": "lorecraft_add_comment", "arguments": {"path": path, "parent_id": 2, "body": "Via path"}})),
            request(
                2,
                "tools/call",
                json!({"name": "lorecraft_add_comment", "arguments": {"file": path, "parent_id": 2, "body": "Via legacy file"}}),
            ),
            request(3, "tools/list", json!({})),
        ],
        &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    );
    for response in &responses[..2] {
        assert_eq!(response["result"]["isError"], false, "{response}");
    }
    let first_id = content(&responses[0])["id"].as_u64().expect("comment id");
    let second_id = content(&responses[1])["id"].as_u64().expect("comment id");
    let project = storage::read_project(&fixture.0).expect("read persisted project");
    assert_eq!(project.node(first_id).expect("first comment").content, "Via path");
    assert_eq!(project.node(second_id).expect("second comment").content, "Via legacy file");
    let tools = responses[2]["result"]["tools"].as_array().expect("tools");
    let add_comment = tools.iter().find(|tool| tool["name"] == "lorecraft_add_comment").expect("add_comment tool");
    let properties = add_comment["inputSchema"]["properties"].as_object().expect("properties");
    assert!(properties.contains_key("path"));
    assert!(!properties.contains_key("file"));
    let required = add_comment["inputSchema"]["required"].as_array().expect("required");
    assert!(required.iter().any(|name| name == "path"));
    assert!(add_comment["annotations"]["readOnlyHint"] == false);
    assert!(add_comment["annotations"]["destructiveHint"] == false);
    assert!(add_comment["annotations"]["idempotentHint"] == false);
}

#[test]
fn update_dialogue_node_replaces_lines_and_updates_text_in_place() {
    let fixture = Fixture::new();
    let mut project = storage::read_project(&fixture.0).expect("read fixture");
    let character_id = project.add_character(Character { name: "Alice".into(), ..Default::default() });
    let dialogue_id = project.add_node(NodeKind::Dialogue, "Conversation", [0.0, 0.0]);
    {
        let node = project.node_mut(dialogue_id).expect("dialogue node");
        node.speaker_id = Some(character_id);
        node.dialogue_lines =
            vec![DialogueLine { speaker_id: Some(character_id), text: "Original".into() }, DialogueLine { speaker_id: None, text: "Second".into() }];
    }
    storage::save_project(&fixture.0, &project).expect("save fixture");
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange_with_mode(
        &[
            request(
                1,
                "tools/call",
                json!({
                    "name": "lorecraft_update_node",
                    "arguments": {
                        "path": path,
                        "node_id": dialogue_id,
                        "dialogue_lines": [
                            {"speaker_id": character_id, "text": "Line one"},
                            {"speaker_id": null, "text": "Line two"}
                        ]
                    }
                }),
            ),
            request(2, "tools/call", json!({"name": "lorecraft_get_node", "arguments": {"path": path, "node_id": dialogue_id}})),
            request(
                3,
                "tools/call",
                json!({"name": "lorecraft_update_node", "arguments": {"path": path, "node_id": dialogue_id, "body": "Revised last line"}}),
            ),
            request(4, "tools/call", json!({"name": "lorecraft_get_node", "arguments": {"path": path, "node_id": dialogue_id}})),
        ],
        &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    );
    for response in [&responses[0], &responses[1], &responses[3]] {
        assert_eq!(response["result"]["isError"], false, "{response}");
    }
    let replaced = content(&responses[1]);
    let lines = replaced["dialogue_lines"].as_array().expect("dialogue_lines");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["speaker_id"], character_id);
    assert_eq!(lines[0]["text"], "Line one");
    assert!(lines[1]["speaker_id"].is_null());
    assert_eq!(lines[1]["text"], "Line two");

    assert_eq!(responses[2]["result"]["isError"], true, "{}", responses[2]);
    let error = responses[2]["result"]["content"][0]["text"].as_str().expect("error text");
    assert!(error.contains("dialogue_lines"), "{error}");
    let updated = content(&responses[3]);
    let lines = updated["dialogue_lines"].as_array().expect("dialogue_lines");
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0]["speaker_id"], character_id);
    assert_eq!(lines[0]["text"], "Line one");
    assert!(lines[1]["speaker_id"].is_null());
    assert_eq!(lines[1]["text"], "Line two");

    // Empty legacy dialogue lines preserve the node's speaker_id when body is first set.
    let legacy_id = project.add_node(NodeKind::Dialogue, "Legacy", [0.0, 0.0]);
    project.node_mut(legacy_id).expect("legacy node").speaker_id = Some(character_id);
    storage::save_project(&fixture.0, &project).expect("save legacy fixture");
    let responses = exchange_with_mode(
        &[
            request(
                1,
                "tools/call",
                json!({"name": "lorecraft_update_node", "arguments": {"path": path, "node_id": legacy_id, "body": "Fresh line"}}),
            ),
            request(2, "tools/call", json!({"name": "lorecraft_get_node", "arguments": {"path": path, "node_id": legacy_id}})),
        ],
        &["--mode", "full", "--root", fixture.0.parent().expect("root").to_str().expect("UTF-8 root")],
    );
    for response in &responses {
        assert_eq!(response["result"]["isError"], false, "{response}");
    }
    let updated = content(&responses[1]);
    let lines = updated["dialogue_lines"].as_array().expect("dialogue_lines");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["speaker_id"], character_id);
    assert_eq!(lines[0]["text"], "Fresh line");
}

#[test]
fn lists_characters_and_returns_empty_array_when_none() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let empty = exchange(&[request(1, "tools/call", json!({"name": "lorecraft_list_characters", "arguments": {"path": path}}))]);
    assert_eq!(empty[0]["result"]["isError"], false, "{}", empty[0]);
    assert_eq!(content(&empty[0])["characters"].as_array().expect("characters").len(), 0);

    let mut project = storage::read_project(&fixture.0).expect("read fixture");
    let alice_id = project.add_character(Character { name: "Alice".into(), role: "Protagonist".into(), ..Default::default() });
    let bob_id = project.add_character(Character { name: "Bob".into(), role: "Rival".into(), ..Default::default() });
    storage::save_project(&fixture.0, &project).expect("save fixture");
    let responses = exchange(&[request(1, "tools/call", json!({"name": "lorecraft_list_characters", "arguments": {"path": path}}))]);
    assert_eq!(responses[0]["result"]["isError"], false, "{}", responses[0]);
    let characters = content(&responses[0])["characters"].as_array().expect("characters").clone();
    assert_eq!(characters.len(), 2);
    let alice = characters.iter().find(|character| character["id"] == alice_id).expect("Alice");
    assert_eq!(alice["name"], "Alice");
    assert_eq!(alice["role"], "Protagonist");
    assert!(alice.get("vars").is_some());
    assert!(alice.get("age").is_some());
    let bob = characters.iter().find(|character| character["id"] == bob_id).expect("Bob");
    assert_eq!(bob["name"], "Bob");
    assert_eq!(bob["role"], "Rival");
}

#[test]
fn get_node_exposes_dialogue_lines_speaker_and_note_metadata() {
    let fixture = Fixture::new();
    let mut project = storage::read_project(&fixture.0).expect("read fixture");
    let character_id = project.add_character(Character { name: "Alice".into(), ..Default::default() });
    let dialogue_id = project.add_node(NodeKind::Dialogue, "Conversation", [0.0, 0.0]);
    {
        let node = project.node_mut(dialogue_id).expect("dialogue node");
        node.speaker_id = Some(character_id);
        node.dialogue_lines = vec![DialogueLine { speaker_id: Some(character_id), text: "Hello".into() }];
        node.lore_note = Some("World lore".into());
        node.gameplay_note = Some("Quest hook".into());
        node.reference_note = Some("See chapter 2".into());
    }
    storage::save_project(&fixture.0, &project).expect("save fixture");
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange(&[request(1, "tools/call", json!({"name": "lorecraft_get_node", "arguments": {"path": path, "node_id": dialogue_id}}))]);
    assert_eq!(responses[0]["result"]["isError"], false, "{}", responses[0]);
    let node = content(&responses[0]);
    assert_eq!(node["speaker_id"], character_id);
    let lines = node["dialogue_lines"].as_array().expect("dialogue_lines");
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0]["speaker_id"], character_id);
    assert_eq!(lines[0]["text"], "Hello");
    assert_eq!(node["lore_note"], "World lore");
    assert_eq!(node["gameplay_note"], "Quest hook");
    assert_eq!(node["reference_note"], "See chapter 2");
    assert!(node["state_changes"].is_array());
    assert!(node.get("option_mode").is_some());
    assert!(node.get("redirect_target").is_some());
    let outputs = node["outputs"].as_array().expect("outputs");
    assert!(outputs.iter().all(|output| output.get("label").is_some()));
}

#[test]
fn rejects_invalid_mode_flag() {
    let output = Command::new(env!("CARGO_BIN_EXE_lorecraft-mcp"))
        .args(["--mode", "bogus"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .expect("run server");
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("Invalid mode"), "{stderr}");
}

#[test]
fn root_flag_allows_inside_and_rejects_outside_paths() {
    let temp_dir = std::env::temp_dir().join(format!("lorecraft-root-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&temp_dir);
    let inside_path = temp_dir.join("inside.lorecraft");
    storage::save_project(&inside_path, &LoreCraftProject::new_empty("Inside")).unwrap();

    let outside_dir = std::env::temp_dir().join(format!("lorecraft-outside-test-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&outside_dir);
    let outside_path = outside_dir.join("outside.lorecraft");
    storage::save_project(&outside_path, &LoreCraftProject::new_empty("Outside")).unwrap();

    let root_arg = temp_dir.to_str().unwrap();

    // 1. Reading and commenting on inside file works
    let responses = exchange_with_mode(
        &[
            request(1, "tools/call", json!({"name": "lorecraft_validate", "arguments": {"path": "inside.lorecraft"}})),
            request(
                2,
                "tools/call",
                json!({"name": "lorecraft_add_comment", "arguments": {"file": "inside.lorecraft", "parent_id": 2, "body": "Note"}}),
            ),
        ],
        &["--mode", "comment-only", "--root", root_arg],
    );
    assert_eq!(responses[0]["result"]["isError"], false, "{}", responses[0]);
    assert_eq!(responses[1]["result"]["isError"], false, "{}", responses[1]);

    // 2. Accessing outside file via relative parent traversal or absolute path outside root is rejected
    let outside_abs = outside_path.to_str().unwrap();
    let responses = exchange_with_mode(
        &[
            request(1, "tools/call", json!({"name": "lorecraft_validate", "arguments": {"path": "../outside-test/outside.lorecraft"}})),
            request(2, "tools/call", json!({"name": "lorecraft_validate", "arguments": {"path": outside_abs}})),
        ],
        &["--root", root_arg],
    );
    for response in &responses {
        assert_eq!(response["result"]["isError"], true, "{response}");
        let text = response["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("escapes allowed root directory") || text.contains("Parent directory"), "{text}");
    }

    let _ = std::fs::remove_file(&inside_path);
    let _ = std::fs::remove_file(&outside_path);
    let _ = std::fs::remove_dir(&temp_dir);
    let _ = std::fs::remove_dir(&outside_dir);
}

#[test]
fn default_mode_is_read_only_without_root() {
    let fixture = Fixture::new();
    let path = fixture.0.to_str().expect("UTF-8 path");
    let responses = exchange(&[
        request(1, "tools/list", json!({})),
        request(2, "tools/call", json!({"name": "lorecraft_validate", "arguments": {"path": path}})),
        request(3, "tools/call", json!({"name": "lorecraft_create_node", "arguments": {"path": path, "kind": "Scene", "title": "Blocked"}})),
    ]);
    let names = tool_names(&responses[0]);
    assert_eq!(names.len(), 6);
    assert!(!names.contains(&"lorecraft_add_comment".to_string()));
    assert!(!names.contains(&"lorecraft_create_node".to_string()));
    assert_eq!(responses[1]["result"]["isError"], false, "{}", responses[1]);
    assert_eq!(responses[2]["error"]["code"], -32602);
    let message = responses[2]["error"]["message"].as_str().expect("mode error");
    assert!(message.contains("read-only"), "{message}");
}

#[test]
fn mutating_modes_fail_without_root() {
    for mode in ["comment-only", "full"] {
        let output = Command::new(env!("CARGO_BIN_EXE_lorecraft-mcp"))
            .args(["--mode", mode])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .output()
            .expect("run server");
        assert!(!output.status.success(), "mode {mode} should reject missing --root");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("--root"), "{stderr}");
    }
}

#[test]
fn mutating_modes_succeed_with_root() {
    for (mode, expected_tools, tool) in [
        (
            "comment-only",
            7,
            json!({"name": "lorecraft_add_comment", "arguments": {"path": "story.lorecraft", "parent_id": 2, "body": "Review note"}}),
        ),
        ("full", 10, json!({"name": "lorecraft_create_node", "arguments": {"path": "story.lorecraft", "kind": "Scene", "title": "Rooted Scene"}})),
    ] {
        let root = std::env::temp_dir().join(format!("lorecraft-mcp-root-{}-{mode}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("create root");
        storage::save_project(&root.join("story.lorecraft"), &LoreCraftProject::new_empty("Rooted")).expect("save fixture");
        let root_arg = root.to_str().expect("UTF-8 root");
        let responses =
            exchange_with_mode(&[request(1, "tools/list", json!({})), request(2, "tools/call", tool)], &["--mode", mode, "--root", root_arg]);
        assert_eq!(tool_names(&responses[0]).len(), expected_tools);
        assert_eq!(responses[1]["result"]["isError"], false, "{}", responses[1]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
