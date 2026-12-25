use crate::characters::{StateChange, StateOp, StateVar};
use crate::graph::{GraphNode, LoreCraftProject, NodeKind, OptionMode};
use serde::Serialize;
use std::collections::HashSet;

/// Controls optional filtering applied to generated export text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ExportOptions {
    /// Include comment nodes in the export (default false).
    #[serde(default)]
    pub include_comments: bool,
    /// Include TODO nodes in the export (default false).
    #[serde(default)]
    pub include_todos: bool,
    /// Optional 1-based inclusive chapter range filter.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub chapter_range: Option<(usize, usize)>,
}

const ENGINE_SCHEMA_VERSION: u32 = 1;

/// Returns the ordered nodes visible in an export, applying the chapter range.
fn filter_chapter_range<'a>(ordered: &[&'a GraphNode], options: ExportOptions) -> Vec<&'a GraphNode> {
    let Some((mut start, mut end)) = options.chapter_range else {
        return ordered.to_vec();
    };
    if start > end {
        std::mem::swap(&mut start, &mut end);
    }
    start = start.max(1);
    end = end.max(start);
    let has_chapters = ordered.iter().any(|node| node.kind == NodeKind::Chapter);
    if !has_chapters {
        return ordered.to_vec();
    }
    let mut chapter = 0usize;
    let mut kept = Vec::new();
    for node in ordered {
        if node.kind == NodeKind::Chapter {
            chapter += 1;
        }
        if node.kind == NodeKind::TitlePage || (chapter >= start && chapter <= end) {
            kept.push(*node);
        }
    }
    kept
}

/// Visit structural links in story order. Redirects remain references and do not
/// change the order of parallel acts or options.
fn ordered_nodes(project: &LoreCraftProject) -> Vec<&GraphNode> {
    let mut visited = HashSet::new();
    let mut ordered = Vec::new();
    let title = project.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).map(|node| node.id);
    let roots = title.into_iter().chain(project.nodes.iter().map(|node| node.id));
    for root in roots {
        let mut pending = vec![root];
        while let Some(id) = pending.pop() {
            if !visited.insert(id) {
                continue;
            }
            let Some(node) = project.node(id) else { continue };
            ordered.push(node);
            let children: Vec<_> = node.outputs.iter().filter_map(|port| port.target).collect();
            let mut priority = Vec::new();
            match node.kind {
                NodeKind::TitlePage => {
                    priority.extend(children.iter().copied().filter(|id| project.node(*id).is_some_and(|n| n.kind == NodeKind::Chapter)))
                }
                NodeKind::Choice => {
                    let options = || children.iter().copied().filter(|id| project.node(*id).is_some_and(|n| n.kind == NodeKind::Option));
                    priority.extend(node.primary_option_id.filter(|id| options().any(|target| target == *id)));
                    priority.extend(options());
                }
                _ => priority.extend(project.spine_child(node, &children)),
            }
            let mut added = HashSet::new();
            priority.extend(children);
            let next: Vec<_> = priority.into_iter().filter(|id| added.insert(*id)).collect();
            pending.extend(next.into_iter().rev());
        }
    }
    ordered
}

fn components(node: &GraphNode) -> Vec<(&'static str, &str)> {
    let mut result = Vec::new();
    if node.is_lore_active() {
        result.push(("Lore", node.lore_note.as_deref().unwrap_or_default()));
    }
    if node.is_gameplay_active() {
        result.push(("Gameplay", node.gameplay_note.as_deref().unwrap_or_default()));
    }
    if node.is_reference_active() {
        result.push(("Reference", node.reference_note.as_deref().unwrap_or_default()));
    }
    result
}

fn single_line(value: &str) -> String {
    value.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn slugline(location: &str) -> String {
    let location = single_line(location).to_uppercase();
    if ["INT.", "EXT.", "EST.", "INT/EXT.", "INT./EXT.", "I/E."].iter().any(|prefix| location.starts_with(prefix)) {
        location
    } else {
        format!(".{location}")
    }
}

fn fountain(project: &LoreCraftProject, nodes: &[&GraphNode], options: ExportOptions) -> String {
    let mut blocks = Vec::new();
    if let Some(title) = nodes.iter().find(|node| node.kind == NodeKind::TitlePage) {
        let meta = title.title_page.clone().unwrap_or_default();
        let name = if meta.title.trim().is_empty() { &project.project_name } else { &meta.title };
        let metadata: Vec<_> = [
            ("Title", name.as_str()),
            ("Author", meta.author.as_str()),
            ("Draft date", meta.draft_date.as_str()),
            ("Contact", meta.contact.as_str()),
            ("Logline", meta.logline.as_str()),
        ]
        .into_iter()
        .filter(|(_, value)| !value.trim().is_empty())
        .map(|(key, value)| format!("{key}: {}", single_line(value)))
        .collect();
        if !metadata.is_empty() {
            blocks.push(metadata.join("\n"));
        }
    }
    for node in nodes {
        if matches!(node.kind, NodeKind::TitlePage | NodeKind::Lore | NodeKind::State | NodeKind::Material | NodeKind::Drawing) {
            continue;
        }
        if node.kind == NodeKind::Comment && !options.include_comments {
            continue;
        }
        if node.kind == NodeKind::Todo && !options.include_todos {
            continue;
        }
        if !node.location.trim().is_empty() {
            blocks.push(slugline(&node.location));
        }
        match node.kind {
            NodeKind::Chapter => blocks.push(format!("# {}", single_line(&node.title).to_uppercase())),
            NodeKind::Dialogue => {
                for index in 0..node.dialogue_line_count() {
                    if let Some(line) = node.dialogue_line(index) {
                        let speaker = line
                            .speaker_id
                            .and_then(|id| project.characters.iter().find(|c| c.id == id))
                            .map(|c| single_line(&c.name))
                            .filter(|name| !name.is_empty())
                            .unwrap_or_else(|| "NARRATOR".into())
                            .to_uppercase();
                        for paragraph in line.text.trim().split("\n\n").filter(|text| !text.trim().is_empty()) {
                            blocks.push(format!("{speaker}\n{}", paragraph.trim()));
                        }
                    }
                }
            }
            NodeKind::Jump => {
                let target = node.redirect_target.and_then(|id| project.node(id)).map(|n| single_line(&n.title)).unwrap_or_else(|| "Unknown".into());
                blocks.push(format!("[[Jump -> {target}]]"));
            }
            _ => {
                let text = node.story_text();
                if !text.trim().is_empty() {
                    blocks.push(text.trim().to_owned());
                }
            }
        }
    }
    blocks.join("\n\n")
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum EngineKind {
    TitlePage,
    Scene,
    Quest,
    Choice,
    Option,
    Todo,
    Lore,
    End,
    State,
    Chapter,
    Dialogue,
    Jump,
    Comment,
    Material,
    Drawing,
}

impl From<NodeKind> for EngineKind {
    fn from(kind: NodeKind) -> Self {
        match kind {
            NodeKind::TitlePage => Self::TitlePage,
            NodeKind::Scene => Self::Scene,
            NodeKind::Quest => Self::Quest,
            NodeKind::Choice => Self::Choice,
            NodeKind::Option => Self::Option,
            NodeKind::Todo => Self::Todo,
            NodeKind::Lore => Self::Lore,
            NodeKind::End => Self::End,
            NodeKind::State => Self::State,
            NodeKind::Chapter => Self::Chapter,
            NodeKind::Dialogue => Self::Dialogue,
            NodeKind::Jump => Self::Jump,
            NodeKind::Comment => Self::Comment,
            NodeKind::Material => Self::Material,
            NodeKind::Drawing => Self::Drawing,
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum EngineOptionMode {
    Merge,
    Branch,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum EngineStateOp {
    Set,
    Add,
}

#[derive(Serialize)]
struct EngineChange<'a> {
    character_id: u64,
    key: &'a str,
    op: EngineStateOp,
    value: &'a str,
}

impl<'a> From<&'a StateChange> for EngineChange<'a> {
    fn from(change: &'a StateChange) -> Self {
        Self {
            character_id: change.character_id,
            key: &change.key,
            value: &change.value,
            op: match change.op {
                StateOp::Set => EngineStateOp::Set,
                StateOp::Add => EngineStateOp::Add,
            },
        }
    }
}

#[derive(Serialize)]
struct EngineCharacter<'a> {
    id: u64,
    name: &'a str,
    age: &'a str,
    role: &'a str,
    color: [u8; 3],
    vars: &'a [StateVar],
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
enum EngineVariableKind {
    Bool,
    Int,
    String,
}

impl From<crate::graph::VariableKind> for EngineVariableKind {
    fn from(kind: crate::graph::VariableKind) -> Self {
        match kind {
            crate::graph::VariableKind::Bool => Self::Bool,
            crate::graph::VariableKind::Int => Self::Int,
            crate::graph::VariableKind::String => Self::String,
        }
    }
}

#[derive(Serialize)]
struct EngineVariable<'a> {
    id: u64,
    name: &'a str,
    kind: EngineVariableKind,
    default_value: &'a str,
    description: &'a str,
}

#[derive(Serialize)]
struct EngineOutput<'a> {
    label: &'a str,
    target_id: Option<u64>,
}

#[derive(Serialize)]
struct EngineNode<'a> {
    id: u64,
    kind: EngineKind,
    title: &'a str,
    location: &'a str,
    text: &'a str,
    dialogue_lines: Vec<crate::graph::DialogueLine>,
    outputs: Vec<EngineOutput<'a>>,
    option_mode: EngineOptionMode,
    redirect_target: Option<u64>,
    state_changes: Vec<EngineChange<'a>>,
    jump_target: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    material_path: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    material_kind: Option<&'static str>,
}

#[derive(Serialize)]
struct EngineProject<'a> {
    schema_version: u32,
    title: &'a str,
    start_node_id: Option<u64>,
    characters: Vec<EngineCharacter<'a>>,
    variables: Vec<EngineVariable<'a>>,
    nodes: Vec<EngineNode<'a>>,
}

fn engine_excluded_node(node: &GraphNode, options: ExportOptions) -> bool {
    match node.kind {
        NodeKind::Comment => !options.include_comments,
        NodeKind::Todo => !options.include_todos,
        NodeKind::Drawing => true,
        _ => false,
    }
}

fn engine_json(project: &LoreCraftProject, ordered: &[&GraphNode], options: ExportOptions) -> Option<String> {
    let title_page = ordered.iter().find(|node| node.kind == NodeKind::TitlePage);
    let title = title_page
        .and_then(|node| node.title_page.as_ref())
        .map(|meta| meta.title.as_str())
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(&project.project_name);
    let report = EngineProject {
        schema_version: ENGINE_SCHEMA_VERSION,
        title,
        start_node_id: project.story_start(),
        characters: project
            .characters
            .iter()
            .map(|c| EngineCharacter { id: c.id, name: &c.name, age: &c.age, role: &c.role, color: c.color, vars: &c.vars })
            .collect(),
        variables: project
            .variables
            .iter()
            .map(|v| EngineVariable {
                id: v.id,
                name: &v.name,
                kind: v.kind.clone().into(),
                default_value: &v.default_value,
                description: &v.description,
            })
            .collect(),
        nodes: ordered
            .iter()
            .filter(|node| !engine_excluded_node(node, options))
            .map(|node| EngineNode {
                id: node.id,
                kind: node.kind.into(),
                title: &node.title,
                location: &node.location,
                text: if node.kind == NodeKind::Dialogue { "" } else { &node.content },
                dialogue_lines: (0..node.dialogue_line_count()).filter_map(|i| node.dialogue_line(i).map(|line| line.into_owned())).collect(),
                outputs: node
                    .outputs
                    .iter()
                    .filter(|port| port.target.and_then(|id| project.node(id)).is_none_or(|target| !engine_excluded_node(target, options)))
                    .map(|port| EngineOutput { label: &port.label, target_id: port.target })
                    .collect(),
                option_mode: match node.option_mode {
                    OptionMode::Merge => EngineOptionMode::Merge,
                    OptionMode::Branch => EngineOptionMode::Branch,
                },
                redirect_target: if node.kind == NodeKind::Jump { None } else { node.redirect_target },
                state_changes: node.state_changes.iter().map(EngineChange::from).collect(),
                jump_target: if node.kind == NodeKind::Jump { node.redirect_target } else { None },
                material_path: node.material_path.as_deref(),
                material_kind: node.material_kind.map(|kind| match kind {
                    crate::graph::MaterialKind::Image => "image",
                    crate::graph::MaterialKind::Audio => "audio",
                    crate::graph::MaterialKind::Storyboard => "storyboard",
                    crate::graph::MaterialKind::Other => "other",
                }),
            })
            .collect(),
    };
    serde_json::to_string_pretty(&report).ok()
}

/// Count how many nodes an export with `options` would include for `extension`.
pub fn count_export_nodes(project: &LoreCraftProject, extension: &str, options: ExportOptions) -> usize {
    if extension == "json" {
        return project.nodes.len();
    }
    let ordered = ordered_nodes(project);
    let ordered = filter_chapter_range(&ordered, options);
    ordered
        .iter()
        .filter(|node| {
            if node.kind == NodeKind::Comment && !options.include_comments {
                return false;
            }
            if node.kind == NodeKind::Todo && !options.include_todos {
                return false;
            }
            match extension {
                "fountain" => !matches!(node.kind, NodeKind::TitlePage | NodeKind::Lore | NodeKind::State | NodeKind::Material | NodeKind::Drawing),
                "md" | "txt" => !matches!(node.kind, NodeKind::Material | NodeKind::Drawing),
                "engine-json" => !engine_excluded_node(node, options),
                _ => false,
            }
        })
        .count()
}

/// Generate export text with explicit filtering options.
pub fn generate_export_text_with_options(project: &LoreCraftProject, extension: &str, options: ExportOptions) -> Option<String> {
    if extension == "json" {
        return serde_json::to_string_pretty(project).ok();
    }
    let ordered = ordered_nodes(project);
    let ordered = filter_chapter_range(&ordered, options);
    match extension {
        "fountain" => Some(fountain(project, &ordered, options)),
        "engine-json" => engine_json(project, &ordered, options),
        "md" | "txt" => {
            let mut lines = Vec::new();
            if extension == "md" {
                lines.push(format!("# Project: {}", project.project_name));
                lines.push(String::new());
                lines.push(String::new());
            }
            for node in ordered {
                if matches!(node.kind, NodeKind::Material | NodeKind::Drawing) {
                    continue;
                }
                if node.kind == NodeKind::Comment && !options.include_comments {
                    continue;
                }
                if node.kind == NodeKind::Todo && !options.include_todos {
                    continue;
                }
                if node.kind == NodeKind::Chapter {
                    lines.push(if extension == "md" {
                        format!("# {}", node.title.to_uppercase())
                    } else {
                        format!("=== {} ===", node.title.to_uppercase())
                    });
                } else {
                    lines.push(if extension == "md" { format!("## {}", node.title) } else { format!("[{}]", node.title) });
                }
                let content = node.story_text();
                if !content.is_empty() {
                    lines.push(content.into_owned());
                    if extension == "md" {
                        lines.push(String::new());
                    }
                }
                let notes = components(node);
                if extension == "md" {
                    if !notes.is_empty() {
                        lines.push("### Components".into());
                        for (name, text) in notes {
                            lines.push(format!("#### {name}\n{text}"));
                        }
                        lines.push(String::new());
                    }
                } else {
                    for (name, text) in notes {
                        lines.push(format!("{name}:\n{text}"));
                    }
                    lines.push("---".into());
                }
                lines.push(if extension == "md" { "### Outputs:" } else { "Outputs:" }.into());
                for port in &node.outputs {
                    let target = port.target.and_then(|id| project.node(id)).map(|n| n.title.as_str()).unwrap_or("Unknown");
                    lines.push(format!("- {}: {target}", port.label));
                }
                lines.push(String::new());
            }
            Some(lines.join("\n"))
        }
        _ => None,
    }
}

/// Generate export text using the legacy per-format defaults so CLI/MCP and
/// callers omitting options keep their previous output.
pub fn generate_export_text(project: &LoreCraftProject, extension: &str) -> Option<String> {
    let options = match extension {
        "fountain" => ExportOptions { include_comments: false, include_todos: false, chapter_range: None },
        "engine-json" => ExportOptions { include_comments: true, include_todos: true, chapter_range: None },
        "md" | "txt" => ExportOptions { include_comments: false, include_todos: true, chapter_range: None },
        _ => ExportOptions::default(),
    };
    generate_export_text_with_options(project, extension, options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::Character;
    use crate::graph::{DialogueLine, OutputPort};

    fn connect(project: &mut LoreCraftProject, from: u64, to: u64, label: &str) {
        let id = project.alloc_id();
        project.node_mut(from).unwrap().outputs.push(OutputPort { id, label: label.into(), target: Some(to) });
    }

    #[test]
    fn fountain_export_includes_title_metadata_and_location() {
        let mut project = LoreCraftProject::new_empty("Example");
        if let Some(meta) = project.nodes.iter_mut().find(|node| node.kind == NodeKind::TitlePage).and_then(|node| node.title_page.as_mut()) {
            meta.title = "Example Film".to_string();
            meta.author = "A. Writer".to_string();
        }
        if let Some(scene) = project.nodes.iter_mut().find(|node| node.kind == NodeKind::Scene) {
            scene.location = "INT. TAVERN - NIGHT".to_string();
        }
        let output = generate_export_text(&project, "fountain").unwrap_or_default();
        assert!(output.contains("Title: Example Film"));
        assert!(output.contains("Author: A. Writer"));
        assert!(output.contains("INT. TAVERN - NIGHT"));
    }

    #[test]
    fn traversal_visits_options_in_declared_order() {
        let mut project = LoreCraftProject::new_empty("Story");
        let title = project.nodes[0].id;
        let scene = project.nodes[1].id;
        let choice = project.add_node(NodeKind::Choice, "Choice", [0.0, 0.0]);
        let second = project.add_node(NodeKind::Option, "Option 2", [0.0, 0.0]);
        let first = project.add_node(NodeKind::Option, "Option 1", [0.0, 0.0]);
        connect(&mut project, scene, choice, "Continue");
        connect(&mut project, choice, first, "First");
        connect(&mut project, choice, second, "Second");
        let ids: Vec<_> = ordered_nodes(&project).iter().map(|node| node.id).collect();
        assert_eq!(&ids[..5], &[title, scene, choice, first, second]);
        assert_eq!(ids, ordered_nodes(&project).iter().map(|node| node.id).collect::<Vec<_>>());
    }

    #[test]
    fn fountain_is_clean_and_formats_dialogue_and_locations() {
        let mut project = LoreCraftProject::new_empty("Example");
        let speaker = project.add_character(Character { name: "Alex Smith".into(), ..Default::default() });
        let scene = project.nodes[1].id;
        let node = project.node_mut(scene).unwrap();
        node.location = "INT. TAVERN - NIGHT".into();
        node.content = "The door opens.".into();
        node.lore_note = Some("Secret lore".into());
        node.gameplay_note = Some("Secret gameplay".into());
        node.reference_note = Some("Secret reference".into());
        node.comment_note = Some("Secret comment".into());
        let chapter = project.add_node(NodeKind::Chapter, "Act One", [0.0, 0.0]);
        let dialogue = project.add_node(NodeKind::Dialogue, "Conversation", [0.0, 0.0]);
        project.node_mut(dialogue).unwrap().dialogue_lines = vec![
            DialogueLine { speaker_id: Some(speaker), text: "Hello.".into() },
            DialogueLine { speaker_id: Some(speaker), text: "Come in.".into() },
        ];
        let todo = project.add_node(NodeKind::Todo, "Task", [0.0, 0.0]);
        project.node_mut(todo).unwrap().content = "Secret todo".into();
        let comment = project.add_node(NodeKind::Comment, "Note", [0.0, 0.0]);
        project.node_mut(comment).unwrap().content = "Secret standalone comment".into();
        connect(&mut project, scene, comment, "Note");
        let markdown = generate_export_text(&project, "md").unwrap();
        assert!(!markdown.contains("Secret standalone comment"));
        let jump = project.add_node(NodeKind::Jump, "Jump", [0.0, 0.0]);
        project.node_mut(jump).unwrap().redirect_target = Some(chapter);
        connect(&mut project, scene, chapter, "Continue");
        connect(&mut project, chapter, dialogue, "Continue");
        connect(&mut project, dialogue, jump, "Continue");
        connect(&mut project, jump, todo, "Invalid");
        let output = generate_export_text(&project, "fountain").unwrap();
        assert!(output.contains("Title: Example"));
        assert!(!output.contains("Author:"));
        assert!(output.contains("INT. TAVERN - NIGHT\n\nThe door opens."));
        assert!(output.contains("# ACT ONE"));
        assert!(output.contains("ALEX SMITH\nHello.\n\nALEX SMITH\nCome in."));
        assert!(output.contains("[[Jump -> Act One]]"));
        assert!(!output.contains("Secret"));
        assert!(!output.contains("::"));
    }

    #[test]
    fn fountain_excludes_drawing_nodes_cleanly() {
        let mut project = LoreCraftProject::new_empty("Example");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap_or(0);
        let drawing = project.add_node(NodeKind::Drawing, "Sketch", [0.0, 0.0]);
        let node = project.node_mut(drawing).unwrap();
        node.content = "Secret sketch note".into();
        node.drawing_strokes.push(crate::graph::DrawingStroke { color: [20, 20, 20, 255], width: 4.0, points: vec![[0.1, 0.2], [0.8, 0.9]] });
        connect(&mut project, scene, drawing, "Sketch");
        let fountain = generate_export_text(&project, "fountain").unwrap();
        assert!(!fountain.contains("Sketch"));
        assert!(!fountain.contains("Secret sketch note"));
        let markdown = generate_export_text(&project, "md").unwrap();
        assert!(!markdown.contains("Secret sketch note"));
    }

    #[test]
    fn engine_json_has_typed_story_data_and_project_json_remains_lossless() {
        let mut project = LoreCraftProject::new_empty("Story");
        let speaker = project.add_character(Character { name: "Alex".into(), age: "30".into(), ..Default::default() });
        let dialogue = project.add_node(NodeKind::Dialogue, "Line", [0.0, 0.0]);
        project.node_mut(dialogue).unwrap().dialogue_lines.push(DialogueLine { speaker_id: Some(speaker), text: "Hello".into() });
        let jump = project.add_node(NodeKind::Jump, "Jump", [0.0, 0.0]);
        project.node_mut(jump).unwrap().redirect_target = Some(dialogue);
        let engine: serde_json::Value = serde_json::from_str(&generate_export_text(&project, "engine-json").unwrap()).unwrap();
        assert_eq!(engine["start_node_id"], project.nodes[0].id);
        assert_eq!(engine["characters"][0]["id"], speaker);
        let nodes = engine["nodes"].as_array().unwrap();
        let line = nodes.iter().find(|n| n["id"] == dialogue).unwrap();
        assert_eq!(line["kind"], "dialogue");
        assert_eq!(line["dialogue_lines"][0]["speaker_id"], speaker);
        assert_eq!(line["dialogue_lines"][0]["text"], "Hello");
        assert_eq!(nodes.iter().find(|n| n["id"] == jump).unwrap()["jump_target"], dialogue);
        let full: serde_json::Value = serde_json::from_str(&generate_export_text(&project, "json").unwrap()).unwrap();
        assert_eq!(full, serde_json::to_value(project).unwrap());
    }

    #[test]
    fn engine_json_includes_story_variables() {
        let mut project = LoreCraftProject::new_empty("Story");
        project.add_variable("met_npc".into(), crate::graph::VariableKind::Bool, "true".into(), "Whether the NPC was met".into());
        let engine: serde_json::Value = serde_json::from_str(&generate_export_text(&project, "engine-json").unwrap()).unwrap();
        let variables = engine["variables"].as_array().unwrap();
        assert_eq!(variables.len(), 1);
        assert_eq!(variables[0]["name"], "met_npc");
        assert_eq!(variables[0]["kind"], "bool");
        assert_eq!(variables[0]["default_value"], "true");
        assert_eq!(variables[0]["description"], "Whether the NPC was met");
    }

    #[test]
    fn export_options_filter_comments_todos_and_chapter_range() {
        let mut project = LoreCraftProject::new_empty("Story");
        let scene = project.nodes.iter().find(|n| n.kind == NodeKind::Scene).map(|n| n.id).unwrap();
        let comment = project.add_node(NodeKind::Comment, "Editorial note", [0.0, 0.0]);
        project.node_mut(comment).unwrap().content = "Secret comment".into();
        let todo = project.add_node(NodeKind::Todo, "Task", [0.0, 0.0]);
        project.node_mut(todo).unwrap().content = "Secret todo".into();
        connect(&mut project, scene, comment, "Note");
        let chapter_one = project.add_node(NodeKind::Chapter, "Act One", [0.0, 0.0]);
        let chapter_two = project.add_node(NodeKind::Chapter, "Act Two", [0.0, 0.0]);
        let scene_two = project.add_node(NodeKind::Scene, "Scene Two", [0.0, 0.0]);
        project.node_mut(scene_two).unwrap().content = "Second act scene".into();
        connect(&mut project, chapter_one, chapter_two, "Next");
        connect(&mut project, chapter_two, scene_two, "Next");

        let defaults = ExportOptions::default();
        assert!(!defaults.include_comments);
        assert!(!defaults.include_todos);
        let markdown = generate_export_text_with_options(&project, "md", defaults).unwrap();
        assert!(!markdown.contains("Secret comment"));
        assert!(!markdown.contains("Secret todo"));
        assert!(markdown.contains("Second act scene"));

        let with_notes = ExportOptions { include_comments: true, include_todos: true, ..defaults };
        let markdown = generate_export_text_with_options(&project, "md", with_notes).unwrap();
        assert!(markdown.contains("Secret comment"));
        assert!(markdown.contains("Secret todo"));

        let fountain = generate_export_text_with_options(&project, "fountain", with_notes).unwrap();
        assert!(fountain.contains("Secret comment"));
        assert!(fountain.contains("Secret todo"));

        let first_chapter = ExportOptions { chapter_range: Some((1, 1)), ..defaults };
        let markdown = generate_export_text_with_options(&project, "md", first_chapter).unwrap();
        assert!(markdown.contains("ACT ONE"));
        assert!(!markdown.contains("ACT TWO"));
        assert!(!markdown.contains("Second act scene"));

        let reversed = ExportOptions { chapter_range: Some((2, 1)), ..defaults };
        let markdown = generate_export_text_with_options(&project, "md", reversed).unwrap();
        assert!(markdown.contains("ACT ONE"));
        assert!(markdown.contains("ACT TWO"));
        assert!(markdown.contains("Second act scene"));
    }

    #[test]
    fn engine_json_omits_links_to_excluded_comment_todo_and_drawing_nodes() {
        let mut project = LoreCraftProject::new_empty("Story");
        let scene = project.nodes.iter().find(|n| n.kind == NodeKind::Scene).map(|n| n.id).unwrap();
        let dialogue = project.add_node(NodeKind::Dialogue, "Line", [0.0, 0.0]);
        let comment = project.add_node(NodeKind::Comment, "Note", [0.0, 0.0]);
        let todo = project.add_node(NodeKind::Todo, "Task", [0.0, 0.0]);
        let drawing = project.add_node(NodeKind::Drawing, "Sketch", [0.0, 0.0]);
        connect(&mut project, scene, dialogue, "Continue");
        connect(&mut project, scene, comment, "Note");
        connect(&mut project, scene, todo, "Task");
        connect(&mut project, scene, drawing, "Sketch");
        let engine: serde_json::Value =
            serde_json::from_str(&generate_export_text_with_options(&project, "engine-json", ExportOptions::default()).unwrap()).unwrap();
        let nodes = engine["nodes"].as_array().unwrap();
        assert!(!nodes.iter().any(|n| n["id"] == comment));
        assert!(!nodes.iter().any(|n| n["id"] == todo));
        assert!(!nodes.iter().any(|n| n["id"] == drawing));
        let scene_node = nodes.iter().find(|n| n["id"] == scene).unwrap();
        let targets: Vec<_> = scene_node["outputs"].as_array().unwrap().iter().filter_map(|o| o["target_id"].as_u64()).collect();
        assert_eq!(targets, vec![dialogue]);
    }
}
