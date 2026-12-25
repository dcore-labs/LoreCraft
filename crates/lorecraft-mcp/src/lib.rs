use lorecraft_core::{
    export::generate_export_text,
    graph::{Diagnostic, NodeKind},
    reports, storage,
};
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};

const FORMATS: [&str; 5] = ["fountain", "json", "engine-json", "markdown", "txt"];

/// Permission mode restricting which MCP tools are exposed and callable.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AccessMode {
    #[default]
    ReadOnly,
    CommentOnly,
    Full,
}

impl AccessMode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            "read-only" => Ok(Self::ReadOnly),
            "comment-only" => Ok(Self::CommentOnly),
            "full" => Ok(Self::Full),
            other => Err(format!("Invalid mode: {other}. Expected one of: read-only, comment-only, full")),
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReadOnly => "read-only",
            Self::CommentOnly => "comment-only",
            Self::Full => "full",
        }
    }

    /// Returns `true` when `tool` is exposed and callable in this mode.
    pub fn allows(self, tool: &str) -> bool {
        match tool {
            "lorecraft_validate"
            | "lorecraft_stats"
            | "lorecraft_export"
            | "lorecraft_list_nodes"
            | "lorecraft_get_node"
            | "lorecraft_list_characters" => true,
            "lorecraft_add_comment" => matches!(self, Self::CommentOnly | Self::Full),
            "lorecraft_create_node" | "lorecraft_update_node" | "lorecraft_delete_node" => self == Self::Full,
            _ => false,
        }
    }
}

fn newly_introduced_diagnostics(before: &[Diagnostic], after: &[Diagnostic]) -> Vec<Diagnostic> {
    let mut remaining = before.to_vec();
    let mut introduced = Vec::new();
    for diagnostic in after {
        if let Some(index) = remaining.iter().position(|existing| existing == diagnostic) {
            remaining.remove(index);
        } else {
            introduced.push(diagnostic.clone());
        }
    }
    introduced
}

/// Server state managing access mode and allowed root directory boundaries.
#[derive(Debug, Clone, Default)]
pub struct ServerState {
    pub mode: AccessMode,
    pub root_dir: Option<PathBuf>,
}

impl ServerState {
    pub fn new(mode: AccessMode, root_dir: Option<PathBuf>) -> Self {
        let root_dir = root_dir.map(|path| std::fs::canonicalize(&path).unwrap_or(path));
        Self { mode, root_dir }
    }

    pub fn resolve_allowed_path(&self, raw_path: &str) -> Result<PathBuf, String> {
        let raw = Path::new(raw_path);
        let Some(root) = &self.root_dir else {
            return Ok(raw.to_path_buf());
        };
        let candidate = if raw.is_absolute() { raw.to_path_buf() } else { root.join(raw) };
        if candidate.exists() {
            let canonical = std::fs::canonicalize(&candidate).map_err(|e| format!("Failed to canonicalize path '{raw_path}': {e}"))?;
            if !canonical.starts_with(root) {
                return Err(format!("Path '{raw_path}' escapes allowed root directory"));
            }
            Ok(canonical)
        } else {
            let parent = candidate.parent().ok_or_else(|| format!("Invalid path '{raw_path}'"))?;
            let canonical_parent =
                std::fs::canonicalize(parent).map_err(|e| format!("Parent directory does not exist or cannot be accessed for '{raw_path}': {e}"))?;
            if !canonical_parent.starts_with(root) {
                return Err(format!("Path '{raw_path}' escapes allowed root directory"));
            }
            Ok(candidate)
        }
    }

    fn tools(&self) -> Value {
        tools(self.mode)
    }

    fn call_tool(&self, params: CallParams) -> Result<Value, String> {
        match params.name.as_str() {
            "lorecraft_validate" => {
                let args: PathArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let project = storage::read_project(&path)?;
                let diagnostics = project.validate();
                Ok(json!({"valid": diagnostics.is_empty(), "diagnostics": diagnostics}))
            }
            "lorecraft_stats" => {
                let args: PathArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let project = storage::read_project(&path)?;
                serde_json::to_value(reports::ProjectStats::from_project(&project)).map_err(|e| format!("Stats serialization failed: {e}"))
            }
            "lorecraft_export" => {
                let args: ExportArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                if !FORMATS.contains(&args.format.as_str()) {
                    return Err(format!("Unsupported export format: {}", args.format));
                }
                let path = self.resolve_allowed_path(&args.path)?;
                let project = storage::read_project(&path)?;
                let extension = if args.format == "markdown" { "md" } else { &args.format };
                let output = generate_export_text(&project, extension).ok_or("Export generation failed")?;
                Ok(json!({"text": output}))
            }
            "lorecraft_list_nodes" => {
                let args: PathArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let project = storage::read_project(&path)?;
                let list: Vec<Value> = project
                    .nodes
                    .iter()
                    .map(|node| {
                        let parent_id = project.parent_of(node.id);
                        json!({
                            "id": node.id,
                            "kind": node.kind.english_name(),
                            "title": node.title,
                            "parent_id": parent_id,
                            "primary_option_id": node.primary_option_id,
                            "outputs": node.outputs.iter().filter_map(|p| p.target).collect::<Vec<_>>()
                        })
                    })
                    .collect();
                Ok(json!({"nodes": list}))
            }
            "lorecraft_get_node" => {
                let args: NodeIdArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let project = storage::read_project(&path)?;
                let node = project.node(args.node_id).ok_or_else(|| format!("Node not found: {}", args.node_id))?;
                serde_json::to_value(node).map_err(|e| format!("Node serialization failed: {e}"))
            }
            "lorecraft_list_characters" => {
                let args: PathArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let project = storage::read_project(&path)?;
                let characters = serde_json::to_value(&project.characters).map_err(|e| format!("Characters serialization failed: {e}"))?;
                Ok(json!({"characters": characters}))
            }
            "lorecraft_add_comment" => {
                let args: AddCommentArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let raw_path = args.path.or(args.file).ok_or("Missing required parameter 'path' (legacy alias 'file' is also accepted)")?;
                let path = self.resolve_allowed_path(&raw_path)?;
                let (mut project, stamp) = storage::read_project_with_stamp(&path)?;
                let before_diagnostics = project.validate();
                let pos = {
                    let parent = project.node(args.parent_id).ok_or_else(|| format!("Parent node not found: {}", args.parent_id))?;
                    [parent.pos[0], parent.pos[1] + 300.0]
                };
                let author = args.author.unwrap_or_else(|| "MCP".to_string());
                let title = args.title.unwrap_or_else(|| "Comment".to_string());
                let node_id = project.add_node(NodeKind::Comment, &title, pos);
                {
                    let node = project.node_mut(node_id).ok_or_else(|| format!("Created comment node not found: {node_id}"))?;
                    node.content = args.body;
                    node.comment_author = Some(author.clone());
                    node.comment_created_at = Some(today_date());
                }
                let port_id = project.alloc_id();
                if let Some(parent) = project.node_mut(args.parent_id) {
                    parent.outputs.push(lorecraft_core::graph::OutputPort { id: port_id, label: String::new(), target: Some(node_id) });
                }
                project.repair();
                let introduced = newly_introduced_diagnostics(&before_diagnostics, &project.validate());
                if !introduced.is_empty() {
                    return Err(format!("Validation failed after comment: {introduced:?}"));
                }
                storage::save_project_if_unchanged(&path, &project, &stamp)?;
                Ok(json!({"id": node_id, "parent_id": args.parent_id, "title": title, "author": author}))
            }
            "lorecraft_create_node" => {
                let args: CreateNodeArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let kind = match args.kind.as_str() {
                    "Title Page" | "TitlePage" => lorecraft_core::graph::NodeKind::TitlePage,
                    "Scene" => lorecraft_core::graph::NodeKind::Scene,
                    "Quest" => lorecraft_core::graph::NodeKind::Quest,
                    "Choice" => lorecraft_core::graph::NodeKind::Choice,
                    "Option" => lorecraft_core::graph::NodeKind::Option,
                    "TODO" | "Todo" => lorecraft_core::graph::NodeKind::Todo,
                    "Lore" => lorecraft_core::graph::NodeKind::Lore,
                    "End" => lorecraft_core::graph::NodeKind::End,
                    "State" => lorecraft_core::graph::NodeKind::State,
                    "Chapter" => lorecraft_core::graph::NodeKind::Chapter,
                    "Dialogue" => lorecraft_core::graph::NodeKind::Dialogue,
                    "Jump" => lorecraft_core::graph::NodeKind::Jump,
                    "Comment" => lorecraft_core::graph::NodeKind::Comment,
                    "Material" => lorecraft_core::graph::NodeKind::Material,
                    "Drawing" => lorecraft_core::graph::NodeKind::Drawing,
                    other => return Err(format!("Invalid node kind: {other}")),
                };
                let (mut project, stamp) = storage::read_project_with_stamp(&path)?;
                let before_diagnostics = project.validate();
                if let Some(parent_id) = args.parent_id {
                    project.check_child_kind(parent_id, kind)?;
                }
                if kind == NodeKind::Jump {
                    let Some(target) = args.redirect_target else {
                        return Err("Jump nodes require a redirect_target node ID".to_string());
                    };
                    if project.node(target).is_none() {
                        return Err(format!("Jump redirect_target node not found: {target}"));
                    }
                } else if args.redirect_target.is_some() {
                    return Err("redirect_target can only be used on Jump nodes".to_string());
                }
                let pos = if let Some(parent_id) = args.parent_id {
                    let parent = project.node(parent_id).ok_or_else(|| format!("Parent node not found: {parent_id}"))?;
                    [parent.pos[0], parent.pos[1] + 300.0]
                } else {
                    [0.0, 0.0]
                };
                let node_id = project.add_node(kind, &args.title, pos);
                if let Some(body) = args.body {
                    if let Some(node) = project.node_mut(node_id) {
                        node.content = body;
                    }
                }
                if kind == NodeKind::Jump {
                    if let Some(node) = project.node_mut(node_id) {
                        node.redirect_target = args.redirect_target;
                    }
                }
                if let Some(parent_id) = args.parent_id {
                    let port_id = project.alloc_id();
                    if let Some(parent) = project.node_mut(parent_id) {
                        parent.outputs.push(lorecraft_core::graph::OutputPort { id: port_id, label: String::new(), target: Some(node_id) });
                    }
                }
                project.repair();
                let introduced = newly_introduced_diagnostics(&before_diagnostics, &project.validate());
                if !introduced.is_empty() {
                    return Err(format!("Validation failed after creation: {introduced:?}"));
                }
                storage::save_project_if_unchanged(&path, &project, &stamp)?;
                Ok(json!({"node_id": node_id}))
            }
            "lorecraft_update_node" => {
                let args: UpdateNodeArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let (mut project, stamp) = storage::read_project_with_stamp(&path)?;
                let before_diagnostics = project.validate();
                let node_id = args.node_id;
                let existing = project.node(node_id).ok_or_else(|| format!("Node not found: {node_id}"))?;
                let kind = existing.kind;
                let dialogue_line_count = existing.dialogue_line_count();
                let legacy_multiline = existing.dialogue_lines.is_empty() && existing.content.contains('\n');
                if args.dialogue_lines.is_some() && kind != NodeKind::Dialogue {
                    return Err("dialogue_lines can only be used on Dialogue nodes".to_string());
                }
                if (args.body.is_some() || args.content.is_some()) && kind == NodeKind::Dialogue && (dialogue_line_count > 1 || legacy_multiline) {
                    return Err("Cannot update 'body' on a Dialogue node with multiple lines; use 'dialogue_lines' instead".to_string());
                }
                if let Some(primary_option_id) = args.primary_option_id {
                    if kind != NodeKind::Choice {
                        return Err(format!("primary_option_id can only be set on Choice nodes, not {}", kind.english_name()));
                    }
                    let Some(target) = project.node(primary_option_id) else {
                        return Err(format!("Primary option node not found: {primary_option_id}"));
                    };
                    if target.kind != NodeKind::Option {
                        return Err(format!("Node {primary_option_id} is not an Option node and cannot be the primary option"));
                    }
                    let linked = project
                        .node(node_id)
                        .is_some_and(|node| node.outputs.iter().filter_map(|port| port.target).any(|target| target == primary_option_id));
                    if !linked {
                        return Err(format!("Option node {primary_option_id} is not a child of Choice node {node_id}"));
                    }
                }
                if let Some(redirect_target) = args.redirect_target {
                    if kind != NodeKind::Jump {
                        return Err("redirect_target can only be used on Jump nodes".to_string());
                    }
                    if project.node(redirect_target).is_none() {
                        return Err(format!("Jump redirect_target node not found: {redirect_target}"));
                    }
                }
                let node = project.node_mut(node_id).ok_or_else(|| format!("Node not found: {node_id}"))?;
                if let Some(title) = args.title {
                    node.title = title;
                }
                if let Some(dialogue_lines) = args.dialogue_lines {
                    node.prepare_dialogue_edit();
                    node.dialogue_lines = dialogue_lines
                        .into_iter()
                        .map(|line| lorecraft_core::graph::DialogueLine { speaker_id: line.speaker_id, text: line.text })
                        .collect();
                }
                if let Some(body) = args.body.or(args.content) {
                    if node.kind == NodeKind::Dialogue {
                        if let Some(last_line) = node.dialogue_lines.last_mut() {
                            last_line.text = body;
                        } else {
                            let speaker_id = node.speaker_id;
                            node.content = body.clone();
                            node.prepare_dialogue_edit();
                            if node.dialogue_lines.is_empty() {
                                node.dialogue_lines.push(lorecraft_core::graph::DialogueLine { speaker_id, text: body });
                            }
                        }
                    } else {
                        node.content = body;
                    }
                }
                if let Some(primary_option_id) = args.primary_option_id {
                    node.primary_option_id = Some(primary_option_id);
                }
                if let Some(redirect_target) = args.redirect_target {
                    node.redirect_target = Some(redirect_target);
                }
                project.repair();
                let introduced = newly_introduced_diagnostics(&before_diagnostics, &project.validate());
                if !introduced.is_empty() {
                    return Err(format!("Validation failed after update: {introduced:?}"));
                }
                storage::save_project_if_unchanged(&path, &project, &stamp)?;
                Ok(json!({"success": true}))
            }
            "lorecraft_delete_node" => {
                let args: NodeIdArgs = serde_json::from_value(params.arguments).map_err(|e| format!("Invalid arguments: {e}"))?;
                let path = self.resolve_allowed_path(&args.path)?;
                let (mut project, stamp) = storage::read_project_with_stamp(&path)?;
                let before_diagnostics = project.validate();
                if project.node(args.node_id).is_none() {
                    return Err(format!("Node not found: {}", args.node_id));
                }
                if !project.delete_node(args.node_id) {
                    return Err(format!("Cannot delete node: {}", args.node_id));
                }
                project.repair();
                let introduced = newly_introduced_diagnostics(&before_diagnostics, &project.validate());
                if !introduced.is_empty() {
                    return Err(format!("Validation failed after deletion: {introduced:?}"));
                }
                storage::save_project_if_unchanged(&path, &project, &stamp)?;
                Ok(json!({"success": true}))
            }
            _ => Err(format!("Unknown tool: {}", params.name)),
        }
    }

    /// Handle one JSON-RPC message under this server state. Notifications produce no response.
    pub fn handle_message(&self, request: Value) -> Option<Value> {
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
            "tools/list" => json!({"tools": self.tools()}),
            "tools/call" => {
                let params: CallParams = match serde_json::from_value(params) {
                    Ok(params) => params,
                    Err(_) => return Some(error(id, -32602, "Invalid tool call parameters")),
                };
                if !matches!(
                    params.name.as_str(),
                    "lorecraft_validate"
                        | "lorecraft_stats"
                        | "lorecraft_export"
                        | "lorecraft_list_nodes"
                        | "lorecraft_get_node"
                        | "lorecraft_list_characters"
                        | "lorecraft_add_comment"
                        | "lorecraft_create_node"
                        | "lorecraft_update_node"
                        | "lorecraft_delete_node"
                ) {
                    return Some(error(id, -32602, "Unknown tool"));
                }
                if !self.mode.allows(params.name.as_str()) {
                    return Some(error(id, -32602, &format!("Tool '{}' is not allowed in {} mode", params.name, self.mode.as_str())));
                }
                match self.call_tool(params) {
                    Ok(value) => json!({"content": [{"type": "text", "text": value.to_string()}], "isError": false}),
                    Err(message) => json!({"content": [{"type": "text", "text": message}], "isError": true}),
                }
            }
            _ => return Some(error(id, -32601, "Method not found")),
        };
        Some(json!({"jsonrpc": "2.0", "id": id, "result": result}))
    }

    /// Parse and handle a single newline-delimited message under this server state.
    pub fn handle_line(&self, line: &str) -> Option<Value> {
        match serde_json::from_str(line) {
            Ok(request) => self.handle_message(request),
            Err(_) => Some(error(Value::Null, -32700, "Parse error")),
        }
    }
}

fn tools(mode: AccessMode) -> Value {
    let path = json!({"type": "string", "description": "Filesystem path to the .lorecraft project file"});
    let schema =
        |properties: Value, required: Value| json!({"type": "object", "properties": properties, "required": required, "additionalProperties": false});
    let read_annotations = json!({"readOnlyHint": true, "destructiveHint": false, "idempotentHint": true});
    let write_annotations = json!({"readOnlyHint": false, "destructiveHint": false, "idempotentHint": false});
    let update_annotations = json!({"readOnlyHint": false, "destructiveHint": false, "idempotentHint": true});
    let delete_annotations = json!({"readOnlyHint": false, "destructiveHint": true, "idempotentHint": false});

    let all = json!([
        {
            "name": "lorecraft_validate",
            "description": "Validate a LoreCraft project structure and return validation diagnostics.",
            "inputSchema": schema(json!({"path": path}), json!(["path"])),
            "annotations": read_annotations
        },
        {
            "name": "lorecraft_stats",
            "description": "Return statistical metrics (word count, node counts, choices) for a LoreCraft project.",
            "inputSchema": schema(json!({"path": path}), json!(["path"])),
            "annotations": read_annotations
        },
        {
            "name": "lorecraft_export",
            "description": "Export a LoreCraft project into screenplay format, JSON, engine JSON, markdown, or plain text.",
            "inputSchema": schema(
                json!({
                    "path": path,
                    "format": {"type": "string", "enum": FORMATS, "description": "Export format (fountain, json, engine-json, markdown, txt)"}
                }),
                json!(["path", "format"])
            ),
            "annotations": read_annotations
        },
        {
            "name": "lorecraft_list_nodes",
            "description": "List all nodes in a LoreCraft project with basic metadata, IDs, titles, and connections.",
            "inputSchema": schema(json!({"path": path}), json!(["path"])),
            "annotations": read_annotations
        },
        {
            "name": "lorecraft_get_node",
            "description": "Retrieve full details and content of a single project node by its unique numeric ID.",
            "inputSchema": schema(
                json!({
                    "path": path,
                    "node_id": {"type": "integer", "description": "Unique numeric identifier of the target node"}
                }),
                json!(["path", "node_id"])
            ),
            "annotations": read_annotations
        },
        {
            "name": "lorecraft_list_characters",
            "description": "List all Story Bible characters in a LoreCraft project with their metadata.",
            "inputSchema": schema(json!({"path": path}), json!(["path"])),
            "annotations": read_annotations
        },
        {
            "name": "lorecraft_add_comment",
            "description": "Attach an editorial comment node to a parent node, validate the project, and save atomically.",
            "inputSchema": schema(
                json!({
                    "path": {"type": "string", "description": "Filesystem path to the .lorecraft project file"},
                    "parent_id": {"type": "integer", "description": "Unique numeric identifier of the parent node to attach the comment to"},
                    "body": {"type": "string", "description": "Text content of the comment"},
                    "author": {"type": "string", "description": "Optional author name for the comment (defaults to 'MCP')"},
                    "title": {"type": "string", "description": "Optional title for the comment node"}
                }),
                json!(["path", "parent_id", "body"])
            ),
            "annotations": write_annotations
        },
        {
            "name": "lorecraft_create_node",
            "description": "Create a new node of specified kind, validate the project, and save atomically.",
            "inputSchema": schema(
                json!({
                    "path": path,
                    "kind": {"type": "string", "description": "Node kind (e.g. Scene, Quest, Choice, Option, Todo, Lore, End, State, Chapter, Dialogue, Jump, Comment, Material, Drawing, Title Page)"},
                    "title": {"type": "string", "description": "Title of the new node"},
                    "body": {"type": "string", "description": "Optional text content or dialogue line for the new node"},
                    "parent_id": {"type": "integer", "description": "Optional numeric ID of a parent node to connect from"},
                    "redirect_target": {"type": "integer", "description": "Target node ID for Jump nodes (required when kind is Jump)"}
                }),
                json!(["path", "kind", "title"])
            ),
            "annotations": write_annotations
        },
        {
            "name": "lorecraft_update_node",
            "description": "Update title, body text, or primary option on an existing node, validate, and save atomically.",
            "inputSchema": schema(
                json!({
                    "path": path,
                    "node_id": {"type": "integer", "description": "Unique numeric identifier of the node to update"},
                    "title": {"type": "string", "description": "Optional new title for the node"},
                    "body": {"type": "string", "description": "Optional new body text or dialogue line to update"},
                    "content": {"type": "string", "description": "Alias for body"},
                    "dialogue_lines": {
                        "type": "array",
                        "description": "Optional replacement dialogue lines for Dialogue nodes",
                        "items": {
                            "type": "object",
                            "properties": {
                                "speaker_id": {"type": ["integer", "null"], "description": "Optional speaker character ID"},
                                "text": {"type": "string", "description": "Dialogue line text"}
                            },
                            "required": ["text"],
                            "additionalProperties": false
                        }
                    },
                    "primary_option_id": {"type": "integer", "description": "Optional primary option node ID (must be an Option child of this Choice)"},
                    "redirect_target": {"type": "integer", "description": "Optional target node ID for Jump nodes"}
                }),
                json!(["path", "node_id"])
            ),
            "annotations": update_annotations
        },
        {
            "name": "lorecraft_delete_node",
            "description": "Permanently remove a node by its unique ID from the project, validate, and save atomically.",
            "inputSchema": schema(
                json!({
                    "path": path,
                    "node_id": {"type": "integer", "description": "Unique numeric identifier of the node to delete"}
                }),
                json!(["path", "node_id"])
            ),
            "annotations": delete_annotations
        }
    ]);
    let filtered: Vec<Value> = all
        .as_array()
        .map(|tools| tools.iter().filter(|tool| tool.get("name").and_then(Value::as_str).is_some_and(|name| mode.allows(name))).cloned().collect())
        .unwrap_or_default();
    Value::Array(filtered)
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
#[serde(deny_unknown_fields)]
struct NodeIdArgs {
    path: String,
    node_id: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateNodeArgs {
    path: String,
    kind: String,
    title: String,
    body: Option<String>,
    parent_id: Option<u64>,
    redirect_target: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct UpdateNodeArgs {
    path: String,
    node_id: u64,
    title: Option<String>,
    body: Option<String>,
    content: Option<String>,
    dialogue_lines: Option<Vec<DialogueLineArgs>>,
    primary_option_id: Option<u64>,
    redirect_target: Option<u64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DialogueLineArgs {
    #[serde(default)]
    speaker_id: Option<u64>,
    text: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct AddCommentArgs {
    path: Option<String>,
    file: Option<String>,
    parent_id: u64,
    body: String,
    author: Option<String>,
    title: Option<String>,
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

fn error(id: Value, code: i32, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

/// Returns the current UTC date formatted as `YYYY-MM-DD`.
fn today_date() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|duration| (duration.as_secs() / 86_400) as i64).unwrap_or(0);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}")
}

/// Handle one JSON-RPC message under `mode` and optional `root_dir`.
pub fn handle_message_with_config(request: Value, mode: AccessMode, root_dir: Option<PathBuf>) -> Option<Value> {
    ServerState::new(mode, root_dir).handle_message(request)
}

/// Handle one JSON-RPC message under `mode`. Notifications produce no response.
pub fn handle_message_with_mode(request: Value, mode: AccessMode) -> Option<Value> {
    handle_message_with_config(request, mode, None)
}

/// Handle one JSON-RPC message using the default `ReadOnly` access mode.
pub fn handle_message(request: Value) -> Option<Value> {
    handle_message_with_mode(request, AccessMode::default())
}

/// Parse and handle a single newline-delimited message under `mode` and optional `root_dir`.
pub fn handle_line_with_config(line: &str, mode: AccessMode, root_dir: Option<PathBuf>) -> Option<Value> {
    ServerState::new(mode, root_dir).handle_line(line)
}

/// Parse and handle a single newline-delimited message under `mode`.
pub fn handle_line_with_mode(line: &str, mode: AccessMode) -> Option<Value> {
    handle_line_with_config(line, mode, None)
}

/// Parse and handle a single newline-delimited message using the default `ReadOnly` access mode.
pub fn handle_line(line: &str) -> Option<Value> {
    handle_line_with_mode(line, AccessMode::default())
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

    #[test]
    fn defaults_to_read_only_mode() {
        assert_eq!(AccessMode::default(), AccessMode::ReadOnly);
        let response = handle_message(json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "tools/call",
            "params": {"name": "lorecraft_create_node", "arguments": {"path": "unused.lorecraft", "kind": "Scene", "title": "Blocked"}}
        }))
        .expect("tool call response");
        assert_eq!(response["error"]["code"], -32602);
        assert!(response["error"]["message"].as_str().is_some_and(|message| message.contains("read-only")));
    }

    #[test]
    fn parses_access_modes() {
        assert_eq!(AccessMode::parse("read-only"), Ok(AccessMode::ReadOnly));
        assert_eq!(AccessMode::parse("comment-only"), Ok(AccessMode::CommentOnly));
        assert_eq!(AccessMode::parse("full"), Ok(AccessMode::Full));
        assert!(AccessMode::parse("bogus").is_err());
    }

    #[test]
    fn filters_tools_by_mode() {
        let names = |mode| {
            tools(mode)
                .as_array()
                .map(|tools| tools.iter().filter_map(|tool| tool["name"].as_str().map(str::to_string)).collect::<Vec<_>>())
                .unwrap_or_default()
        };
        assert_eq!(names(AccessMode::ReadOnly).len(), 6);
        assert_eq!(names(AccessMode::CommentOnly).len(), 7);
        assert_eq!(names(AccessMode::Full).len(), 10);
        assert!(!names(AccessMode::ReadOnly).iter().any(|name| name == "lorecraft_add_comment"));
        assert!(names(AccessMode::CommentOnly).iter().any(|name| name == "lorecraft_add_comment"));
    }

    fn test_project_path(label: &str) -> PathBuf {
        use std::sync::atomic::{AtomicU64, Ordering};
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|duration| duration.as_nanos()).unwrap_or(0);
        std::env::temp_dir().join(format!(
            "lorecraft-mcp-unit-{label}-{}-{unique}-{}.lorecraft",
            std::process::id(),
            SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ))
    }

    fn call_tool(state: &ServerState, name: &str, arguments: Value) -> (bool, String) {
        let response = state
            .handle_message(json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "tools/call",
                "params": {"name": name, "arguments": arguments}
            }))
            .expect("tool response");
        let is_error = response["result"]["isError"].as_bool().expect("isError flag");
        let text = response["result"]["content"][0]["text"].as_str().expect("tool text").to_string();
        (is_error, text)
    }

    fn full_server() -> ServerState {
        ServerState::new(AccessMode::Full, None)
    }

    #[test]
    fn checked_save_rejects_external_change_between_read_and_write() {
        use lorecraft_core::graph::LoreCraftProject;
        let path = test_project_path("conflict");
        storage::save_project(&path, &LoreCraftProject::new_empty("Initial")).expect("save initial");
        let (mut project, stamp) = storage::read_project_with_stamp(&path).expect("read with stamp");
        project.project_name = "MCP Update".into();
        storage::save_project(&path, &LoreCraftProject::new_empty("External")).expect("external save");
        let error = storage::save_project_if_unchanged(&path, &project, &stamp).expect_err("conflict must be rejected");
        assert!(error.contains("conflict") && error.contains("changed on disk"), "unexpected error: {error}");
        assert_eq!(storage::read_project(&path).expect("reload").project_name, "External");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn create_and_update_node_share_graph_rules_and_support_jump_targets() {
        use lorecraft_core::graph::{LoreCraftProject, NodeKind};
        let path = test_project_path("rules");
        let mut project = LoreCraftProject::new_empty("Story");
        let scene_id = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).expect("scene").id;
        let end_id = project.add_typed_branch(scene_id, NodeKind::End, 300.0, "Branch", "End").expect("end branch");
        storage::save_project(&path, &project).expect("save fixture");
        let state = full_server();
        let path_text = path.to_str().expect("UTF-8 path");

        let (is_error, text) =
            call_tool(&state, "lorecraft_create_node", json!({"path": path_text, "kind": "Scene", "title": "Bad", "parent_id": end_id}));
        assert!(is_error, "child under End must be rejected");
        assert!(text.contains("End"), "unexpected error: {text}");

        let (is_error, text) =
            call_tool(&state, "lorecraft_create_node", json!({"path": path_text, "kind": "Option", "title": "Bad Option", "parent_id": scene_id}));
        assert!(is_error, "Option under Scene must be rejected");
        assert!(text.contains("Choice"), "unexpected error: {text}");

        let (is_error, text) = call_tool(&state, "lorecraft_create_node", json!({"path": path_text, "kind": "Jump", "title": "No Target"}));
        assert!(is_error, "Jump without redirect_target must be rejected");
        assert!(text.contains("redirect_target"), "unexpected error: {text}");

        let (is_error, text) =
            call_tool(&state, "lorecraft_create_node", json!({"path": path_text, "kind": "Jump", "title": "Jump", "redirect_target": scene_id}));
        assert!(!is_error, "valid Jump creation failed: {text}");
        let jump_id = serde_json::from_str::<Value>(&text).expect("node_id JSON")["node_id"].as_u64().expect("node_id");
        let loaded = storage::read_project(&path).expect("reload");
        let jump = loaded.node(jump_id).expect("jump node");
        assert_eq!(jump.kind, NodeKind::Jump);
        assert_eq!(jump.redirect_target, Some(scene_id));
        assert!(jump.outputs.is_empty());
        assert!(loaded.validate().is_empty());

        let (is_error, text) = call_tool(&state, "lorecraft_update_node", json!({"path": path_text, "node_id": jump_id, "redirect_target": 1}));
        assert!(!is_error, "valid Jump update failed: {text}");
        assert_eq!(storage::read_project(&path).expect("reload").node(jump_id).expect("jump").redirect_target, Some(1));

        let (is_error, text) = call_tool(&state, "lorecraft_update_node", json!({"path": path_text, "node_id": jump_id, "redirect_target": 9999}));
        assert!(is_error, "dangling Jump target must be rejected");
        assert!(text.contains("9999"), "unexpected error: {text}");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn preexisting_diagnostic_does_not_block_unrelated_mcp_edit() {
        use lorecraft_core::graph::{LoreCraftProject, NodeKind};
        let path = test_project_path("diagnostics");
        let mut project = LoreCraftProject::new_empty("Story");
        project.nodes.retain(|node| node.kind != NodeKind::TitlePage);
        let scene_id = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).expect("scene").id;
        assert!(!project.validate().is_empty(), "fixture must contain a pre-existing diagnostic");
        storage::save_project(&path, &project).expect("save fixture");
        let path_text = path.to_str().expect("UTF-8 path");
        let (is_error, text) =
            call_tool(&full_server(), "lorecraft_update_node", json!({"path": path_text, "node_id": scene_id, "title": "Renamed"}));
        assert!(!is_error, "pre-existing diagnostic blocked edit: {text}");
        let loaded = storage::read_project(&path).expect("reload");
        assert_eq!(loaded.node(scene_id).expect("scene").title, "Renamed");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn invalid_primary_option_id_is_rejected_before_repair() {
        use lorecraft_core::graph::{LoreCraftProject, NodeKind};
        let path = test_project_path("primary-option");
        let mut project = LoreCraftProject::new_empty("Story");
        let scene_id = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).expect("scene").id;
        let choice_id = project.add_typed_branch(scene_id, NodeKind::Choice, 300.0, "Branch", "Choice").expect("choice");
        let option_id = project
            .node(choice_id)
            .expect("choice node")
            .outputs
            .iter()
            .filter_map(|port| port.target)
            .find(|id| project.node(*id).is_some_and(|node| node.kind == NodeKind::Option))
            .expect("option");
        storage::save_project(&path, &project).expect("save fixture");
        let state = full_server();
        let path_text = path.to_str().expect("UTF-8 path");

        let (is_error, text) =
            call_tool(&state, "lorecraft_update_node", json!({"path": path_text, "node_id": choice_id, "primary_option_id": 9999}));
        assert!(is_error, "missing primary_option_id must be rejected");
        assert!(text.contains("9999"), "unexpected error: {text}");
        assert_eq!(storage::read_project(&path).expect("reload").node(choice_id).expect("choice").primary_option_id, None);

        let (is_error, text) =
            call_tool(&state, "lorecraft_update_node", json!({"path": path_text, "node_id": choice_id, "primary_option_id": scene_id}));
        assert!(is_error, "non-Option primary_option_id must be rejected");
        assert!(text.contains("Option"), "unexpected error: {text}");

        let (is_error, text) =
            call_tool(&state, "lorecraft_update_node", json!({"path": path_text, "node_id": choice_id, "primary_option_id": option_id}));
        assert!(!is_error, "valid primary_option_id failed: {text}");
        assert_eq!(storage::read_project(&path).expect("reload").node(choice_id).expect("choice").primary_option_id, Some(option_id));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn multiline_dialogue_body_update_is_rejected_with_dialogue_lines_hint() {
        use lorecraft_core::graph::{DialogueLine, LoreCraftProject, NodeKind};
        let path = test_project_path("dialogue");
        let mut project = LoreCraftProject::new_empty("Story");
        let dialogue_id = project.add_node(NodeKind::Dialogue, "Conversation", [0.0, 0.0]);
        project.node_mut(dialogue_id).expect("dialogue").dialogue_lines =
            vec![DialogueLine { speaker_id: None, text: "First".into() }, DialogueLine { speaker_id: None, text: "Second".into() }];
        storage::save_project(&path, &project).expect("save fixture");
        let path_text = path.to_str().expect("UTF-8 path");
        let (is_error, text) =
            call_tool(&full_server(), "lorecraft_update_node", json!({"path": path_text, "node_id": dialogue_id, "body": "Replace all"}));
        assert!(is_error, "multi-line Dialogue body update must be rejected");
        assert!(text.contains("dialogue_lines"), "unexpected error: {text}");
        let loaded = storage::read_project(&path).expect("reload");
        let lines = &loaded.node(dialogue_id).expect("dialogue").dialogue_lines;
        assert_eq!(lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>(), vec!["First", "Second"]);
        let _ = std::fs::remove_file(&path);
    }
}
