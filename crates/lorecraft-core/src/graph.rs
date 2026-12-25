#[path = "graph_branches.rs"]
mod branches;
use crate::characters::{Character, StateChange};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};

pub const PROJECT_VERSION: u32 = 2;

pub fn default_node_width() -> f32 {
    240.0
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub enum VariableKind {
    Bool,
    Int,
    String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct StoryVariable {
    pub id: u64,
    pub name: String,
    pub kind: VariableKind,
    pub default_value: String,
    pub description: String,
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub enum NodeKind {
    TitlePage,
    #[default]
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

impl NodeKind {
    pub const ALL: [Self; 15] = [
        Self::TitlePage,
        Self::Scene,
        Self::Quest,
        Self::Choice,
        Self::Option,
        Self::Todo,
        Self::Lore,
        Self::End,
        Self::State,
        Self::Chapter,
        Self::Dialogue,
        Self::Jump,
        Self::Comment,
        Self::Material,
        Self::Drawing,
    ];

    pub fn is_spine(self) -> bool {
        matches!(self, NodeKind::Scene | NodeKind::State | NodeKind::Chapter | NodeKind::Choice | NodeKind::End | NodeKind::Dialogue | NodeKind::Jump)
    }
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::End | Self::Jump)
    }
    pub fn is_attached(self) -> bool {
        matches!(self, Self::Comment | Self::Material | Self::Drawing)
    }
    pub fn english_name(self) -> &'static str {
        match self {
            NodeKind::TitlePage => "Title Page",
            NodeKind::Scene => "Scene",
            NodeKind::Quest => "Quest",
            NodeKind::Choice => "Choice",
            NodeKind::Option => "Option",
            NodeKind::Todo => "TODO",
            NodeKind::Lore => "Lore",
            NodeKind::End => "End",
            NodeKind::State => "State",
            NodeKind::Chapter => "Chapter",
            NodeKind::Dialogue => "Dialogue",
            NodeKind::Jump => "Jump",
            NodeKind::Comment => "Comment",
            NodeKind::Material => "Material",
            NodeKind::Drawing => "Drawing",
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum MaterialKind {
    Image,
    Audio,
    Storyboard,
    #[default]
    Other,
}

pub fn infer_material_kind(path: &str) -> MaterialKind {
    let ext = path.rsplit_once('.').map(|(_, ext)| ext).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "png" | "jpg" | "jpeg" | "webp" | "bmp" | "gif" => MaterialKind::Image,
        "wav" | "mp3" | "ogg" | "flac" => MaterialKind::Audio,
        _ => MaterialKind::Other,
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OptionMode {
    #[default]
    Merge,
    Branch,
}

/// Workspace profile that tailors defaults for a project without hiding any existing data.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WorkspaceProfile {
    #[default]
    Game,
    Screenplay,
    Novel,
}

/// Capabilities derived from the active workspace profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProfileCapabilities {
    pub default_export_format: &'static str,
    pub preferred_node_kinds: &'static [NodeKind],
    pub starts_in_flow: bool,
}

const SCREENPLAY_NOVEL_KINDS: [NodeKind; 6] =
    [NodeKind::Chapter, NodeKind::Scene, NodeKind::Dialogue, NodeKind::Comment, NodeKind::Material, NodeKind::Drawing];

impl WorkspaceProfile {
    pub fn capabilities(self) -> ProfileCapabilities {
        match self {
            WorkspaceProfile::Game => {
                ProfileCapabilities { default_export_format: "engine-json", preferred_node_kinds: &NodeKind::ALL, starts_in_flow: false }
            }
            WorkspaceProfile::Screenplay => {
                ProfileCapabilities { default_export_format: "fountain", preferred_node_kinds: &SCREENPLAY_NOVEL_KINDS, starts_in_flow: true }
            }
            WorkspaceProfile::Novel => {
                ProfileCapabilities { default_export_format: "markdown", preferred_node_kinds: &SCREENPLAY_NOVEL_KINDS, starts_in_flow: true }
            }
        }
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default, Hash)]
#[serde(default)]
pub struct TitlePageMeta {
    pub title: String,
    pub author: String,
    pub draft_date: String,
    pub contact: String,
    pub logline: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct OutputPort {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub target: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Eq, Debug, Default)]
#[serde(default)]
pub struct DialogueLine {
    pub speaker_id: Option<u64>,
    pub text: String,
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
#[serde(default)]
pub struct DrawingStroke {
    pub color: [u8; 4],
    pub width: f32,
    /// World-space offsets (dx, dy) relative to the parent node's top-left corner (parent.pos).
    /// World-space offsets mean expanding or widening the parent node never stretches or distorts a stroke.
    pub points: Vec<[f32; 2]>,
}

impl DrawingStroke {
    /// Maps the stored parent-relative offsets into world coordinates.
    /// Width and height of the parent are deliberately ignored so resizing never distorts strokes.
    pub fn world_points(&self, parent_pos: [f32; 2]) -> Vec<[f32; 2]> {
        self.points.iter().map(|[dx, dy]| [parent_pos[0] + dx, parent_pos[1] + dy]).collect()
    }

    pub fn resolved_color(&self, paper: bool) -> [u8; 4] {
        resolve_drawing_ink(self.color, paper)
    }
}

/// Returns true for near-neutral ink colors (dark charcoal or near-white) that should adapt to the theme.
pub fn is_neutral_ink(color: [u8; 4]) -> bool {
    let max = color[0].max(color[1]).max(color[2]);
    let min = color[0].min(color[1]).min(color[2]);
    let brightness = (u16::from(color[0]) + u16::from(color[1]) + u16::from(color[2])) / 3;
    u16::from(max - min) <= 24 && !(96..=176).contains(&brightness)
}

/// Makes neutral ink readable on either theme while leaving accent colors untouched.
pub fn resolve_drawing_ink(color: [u8; 4], paper: bool) -> [u8; 4] {
    if !is_neutral_ink(color) {
        return color;
    }
    let brightness = (u16::from(color[0]) + u16::from(color[1]) + u16::from(color[2])) / 3;
    if paper && brightness > 176 {
        [30, 32, 36, color[3]]
    } else if !paper && brightness < 96 {
        [236, 240, 246, color[3]]
    } else {
        color
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct GraphNode {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub kind: NodeKind,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub title_page: Option<TitlePageMeta>,
    #[serde(default)]
    pub pos: [f32; 2],
    #[serde(default = "default_node_width")]
    pub width: f32,
    #[serde(default)]
    pub outputs: Vec<OutputPort>,
    #[serde(default)]
    pub lore_note: Option<String>,
    #[serde(default)]
    pub gameplay_note: Option<String>,
    #[serde(default)]
    pub reference_note: Option<String>,
    #[serde(default)]
    pub comment_note: Option<String>,
    #[serde(default)]
    pub material_path: Option<String>,
    #[serde(default)]
    pub material_kind: Option<MaterialKind>,
    #[serde(default)]
    pub drawing_strokes: Vec<DrawingStroke>,
    #[serde(default)]
    pub lore_hidden: bool,
    #[serde(default)]
    pub gameplay_hidden: bool,
    #[serde(default)]
    pub reference_hidden: bool,
    #[serde(default)]
    pub comment_hidden: bool,
    #[serde(default)]
    pub comment_author: Option<String>,
    #[serde(default)]
    pub comment_created_at: Option<String>,
    #[serde(default)]
    pub state_changes: Vec<StateChange>,
    #[serde(default)]
    pub option_mode: OptionMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub primary_option_id: Option<u64>,
    #[serde(default)]
    pub redirect_target: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub speaker_id: Option<u64>,
    #[serde(default)]
    pub dialogue_lines: Vec<DialogueLine>,
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, serde_json::Value>,
}

impl GraphNode {
    pub fn new(id: u64, kind: NodeKind, title: impl Into<String>) -> Self {
        Self {
            id,
            kind,
            title: title.into(),
            content: String::new(),
            location: String::new(),
            title_page: None,
            pos: [0.0, 0.0],
            width: default_node_width(),
            outputs: Vec::new(),
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            comment_note: None,
            material_path: None,
            material_kind: None,
            drawing_strokes: Vec::new(),
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
            comment_hidden: false,
            comment_author: None,
            comment_created_at: None,
            state_changes: Vec::new(),
            option_mode: OptionMode::default(),
            primary_option_id: None,
            redirect_target: None,
            speaker_id: None,
            dialogue_lines: Vec::new(),
            extra: BTreeMap::new(),
        }
    }

    pub fn is_title_page(&self) -> bool {
        self.kind == NodeKind::TitlePage
    }

    /// Legacy dialogue nodes store a single line in `content` and `speaker_id`.
    pub fn dialogue_line_count(&self) -> usize {
        if self.kind != NodeKind::Dialogue {
            0
        } else if !self.dialogue_lines.is_empty() {
            self.dialogue_lines.len()
        } else {
            usize::from(!self.content.is_empty() || self.speaker_id.is_some())
        }
    }

    pub fn dialogue_line(&self, index: usize) -> Option<std::borrow::Cow<'_, DialogueLine>> {
        if self.kind != NodeKind::Dialogue {
            return None;
        }
        if self.dialogue_lines.is_empty() && index == 0 && self.dialogue_line_count() != 0 {
            return Some(std::borrow::Cow::Owned(DialogueLine { speaker_id: self.speaker_id, text: self.content.clone() }));
        }
        self.dialogue_lines.get(index).map(std::borrow::Cow::Borrowed)
    }

    pub fn story_text(&self) -> std::borrow::Cow<'_, str> {
        if self.kind == NodeKind::Dialogue && !self.dialogue_lines.is_empty() {
            std::borrow::Cow::Owned(self.dialogue_lines.iter().map(|line| line.text.as_str()).collect::<Vec<_>>().join("\n"))
        } else {
            std::borrow::Cow::Borrowed(&self.content)
        }
    }

    /// Materialize the legacy line before editing and clear the legacy fields.
    pub fn prepare_dialogue_edit(&mut self) {
        if self.dialogue_lines.is_empty() && (!self.content.is_empty() || self.speaker_id.is_some()) {
            self.dialogue_lines.push(DialogueLine { speaker_id: self.speaker_id, text: std::mem::take(&mut self.content) });
        }
        self.content.clear();
        self.speaker_id = None;
    }
    pub fn is_deletable(&self) -> bool {
        !self.is_title_page()
    }

    pub fn sync_title_page_title(&mut self, fallback: &str) {
        if self.is_title_page() {
            let title = self.title_page.as_ref().map(|meta| meta.title.trim()).filter(|title| !title.is_empty()).unwrap_or(fallback);
            self.title = title.to_string();
        }
    }
    pub fn is_lore_active(&self) -> bool {
        self.lore_note.is_some() && !self.lore_hidden
    }

    pub fn is_gameplay_active(&self) -> bool {
        self.gameplay_note.is_some() && !self.gameplay_hidden
    }

    pub fn is_reference_active(&self) -> bool {
        self.reference_note.is_some() && !self.reference_hidden
    }

    pub fn has_left_wing(&self, reading_mode: bool) -> bool {
        self.is_lore_active() || (!reading_mode && self.is_reference_active())
    }

    pub fn has_right_wing(&self, reading_mode: bool) -> bool {
        !reading_mode && self.is_gameplay_active()
    }
}

#[derive(Serialize, Deserialize, Clone, PartialEq, Debug)]
pub struct LoreCraftProject {
    #[serde(default)]
    pub version: u32,
    #[serde(default)]
    pub project_name: String,
    #[serde(default)]
    pub nodes: Vec<GraphNode>,
    #[serde(default)]
    pub next_id: u64,
    #[serde(default)]
    pub pan: [f32; 2],
    #[serde(default)]
    pub zoom: f32,
    #[serde(default)]
    pub characters: Vec<Character>,
    #[serde(default = "first_character_id")]
    pub next_character_id: u64,
    #[serde(default)]
    pub profile: WorkspaceProfile,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub variables: Vec<StoryVariable>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script_text: Option<String>,
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn first_character_id() -> u64 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum DiagnosticKind {
    DuplicateNodeId,
    DanglingRedirect,
    InvalidCharacterReference,
    MissingTitlePage,
    MultipleTitlePages,
    DanglingPort,
    NextIdUnderflow,
    NextCharacterIdUnderflow,
    InvalidSpeaker,
    MissingJumpTarget,
    DanglingJumpTarget,
    JumpHasOutputs,
    OrphanedNode,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Diagnostic {
    pub kind: DiagnosticKind,
    pub node_id: Option<u64>,
    pub related_id: Option<u64>,
}

impl LoreCraftProject {
    /// Compare project content while ignoring positions assigned by automatic layout.
    pub fn same_content(&self, other: &Self) -> bool {
        self.next_character_id == other.next_character_id && self.same_edit_content(other)
    }

    pub fn same_edit_content(&self, other: &Self) -> bool {
        self.version == other.version
            && self.project_name == other.project_name
            && self.profile == other.profile
            && self.script_text == other.script_text
            && self.next_id == other.next_id
            && self.characters == other.characters
            && self.variables == other.variables
            && self.extra == other.extra
            && self.nodes.len() == other.nodes.len()
            && self.nodes.iter().zip(&other.nodes).all(|(left, right)| {
                let GraphNode {
                    id,
                    kind,
                    title,
                    content,
                    location,
                    title_page,
                    pos: _,
                    width,
                    outputs,
                    lore_note,
                    gameplay_note,
                    reference_note,
                    comment_note,
                    material_path,
                    material_kind,
                    drawing_strokes,
                    lore_hidden,
                    gameplay_hidden,
                    reference_hidden,
                    comment_hidden,
                    comment_author,
                    comment_created_at,
                    state_changes,
                    option_mode,
                    primary_option_id,
                    redirect_target,
                    speaker_id,
                    dialogue_lines,
                    extra,
                } = left;
                id == &right.id
                    && kind == &right.kind
                    && title == &right.title
                    && content == &right.content
                    && location == &right.location
                    && title_page == &right.title_page
                    && width == &right.width
                    && outputs == &right.outputs
                    && lore_note == &right.lore_note
                    && gameplay_note == &right.gameplay_note
                    && reference_note == &right.reference_note
                    && comment_note == &right.comment_note
                    && material_path == &right.material_path
                    && material_kind == &right.material_kind
                    && drawing_strokes == &right.drawing_strokes
                    && lore_hidden == &right.lore_hidden
                    && gameplay_hidden == &right.gameplay_hidden
                    && reference_hidden == &right.reference_hidden
                    && comment_hidden == &right.comment_hidden
                    && comment_author == &right.comment_author
                    && comment_created_at == &right.comment_created_at
                    && state_changes == &right.state_changes
                    && option_mode == &right.option_mode
                    && primary_option_id == &right.primary_option_id
                    && redirect_target == &right.redirect_target
                    && speaker_id == &right.speaker_id
                    && dialogue_lines == &right.dialogue_lines
                    && extra == &right.extra
            })
    }

    pub fn new_empty(name: &str) -> Self {
        let mut title_page = GraphNode::new(1, NodeKind::TitlePage, name);
        title_page.title_page = Some(TitlePageMeta { title: name.to_string(), ..Default::default() });
        Self {
            version: PROJECT_VERSION,
            project_name: name.to_string(),
            nodes: vec![title_page],
            next_id: 4,
            pan: [270.0, 210.0],
            zoom: 1.0,
            characters: Vec::new(),
            next_character_id: first_character_id(),
            profile: WorkspaceProfile::default(),
            variables: Vec::new(),
            script_text: None,
            extra: BTreeMap::new(),
        }
        .with_initial_scene()
    }

    fn with_initial_scene(mut self) -> Self {
        let mut scene = GraphNode::new(2, NodeKind::Scene, "Scene 1");
        scene.pos = [0.0, 300.0];
        self.nodes.push(scene);
        if let Some(title) = self.node_mut(1) {
            title.outputs.push(OutputPort { id: 3, label: "Continue".to_string(), target: Some(2) });
        }
        self
    }

    pub fn node(&self, id: u64) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    /// Returns the ID of the story's starting node.
    /// Prefers a `TitlePage`; otherwise picks the first root `Chapter` or `Scene`
    /// with no incoming outputs or redirects.
    pub fn story_start(&self) -> Option<u64> {
        self.nodes
            .iter()
            .find(|node| node.kind == NodeKind::TitlePage)
            .or_else(|| {
                let incoming: HashSet<_> =
                    self.nodes.iter().flat_map(|node| node.outputs.iter().filter_map(|port| port.target).chain(node.redirect_target)).collect();
                self.nodes.iter().find(|node| matches!(node.kind, NodeKind::Chapter | NodeKind::Scene) && !incoming.contains(&node.id))
            })
            .map(|node| node.id)
    }

    pub fn character_mut(&mut self, id: u64) -> Option<&mut Character> {
        self.characters.iter_mut().find(|character| character.id == id)
    }
    pub fn add_character(&mut self, mut character: Character) -> u64 {
        let id = self.next_character_id;
        self.next_character_id += 1;
        character.id = id;
        self.characters.push(character);
        id
    }
    pub fn add_variable(&mut self, name: String, kind: VariableKind, default_value: String, description: String) -> u64 {
        let id = self.variables.iter().map(|variable| variable.id).max().unwrap_or(0).saturating_add(1);
        self.variables.push(StoryVariable { id, name, kind, default_value, description });
        id
    }

    pub fn delete_variable(&mut self, id: u64) -> bool {
        let before = self.variables.len();
        self.variables.retain(|variable| variable.id != id);
        self.variables.len() != before
    }

    pub fn delete_character(&mut self, id: u64) {
        self.characters.retain(|character| character.id != id);
        for node in &mut self.nodes {
            node.state_changes.retain(|change| change.character_id != id);
            if node.speaker_id == Some(id) {
                node.speaker_id = None;
            }
            for line in &mut node.dialogue_lines {
                if line.speaker_id == Some(id) {
                    line.speaker_id = None;
                }
            }
        }
    }

    pub fn node_mut(&mut self, id: u64) -> Option<&mut GraphNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn add_node(&mut self, kind: NodeKind, title: &str, pos: [f32; 2]) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        let mut node = GraphNode::new(id, kind, title);
        node.pos = pos;
        self.nodes.push(node);
        id
    }

    pub fn next_node_title(&self, scene_word: &str) -> String {
        let prefix = format!("{} ", scene_word);
        let next = self.nodes.iter().filter_map(|node| node.title.strip_prefix(&prefix)?.parse::<u64>().ok()).max().unwrap_or(0) + 1;
        format!("{} {}", scene_word, next)
    }

    #[allow(dead_code)]
    pub fn add_output(&mut self, src: u64) {
        if self.node(src).is_none_or(|node| node.kind.is_terminal()) {
            return;
        }
        let id = self.alloc_id();
        if let Some(node) = self.nodes.iter_mut().find(|n| n.id == src) {
            node.outputs.push(OutputPort { id, label: String::new(), target: None });
        }
    }

    fn max_graph_id(&self) -> u64 {
        self.nodes.iter().flat_map(|node| std::iter::once(node.id).chain(node.outputs.iter().map(|port| port.id))).max().unwrap_or(0)
    }

    fn max_character_id(&self) -> u64 {
        self.characters
            .iter()
            .map(|character| character.id)
            .chain(self.nodes.iter().flat_map(|node| node.state_changes.iter().map(|change| change.character_id)))
            .max()
            .unwrap_or(0)
    }

    /// Validates structural integrity. Linear chapters/scenes without branching
    /// `Choice`/`Option` nodes are valid for every profile, including `Screenplay`
    /// and `Novel`, which never emit branching warnings.
    pub fn validate(&self) -> Vec<Diagnostic> {
        let mut diagnostics = Vec::new();
        let mut report = |kind, node_id, related_id| diagnostics.push(Diagnostic { kind, node_id, related_id });
        let mut ids = HashSet::new();
        let characters: HashSet<_> = self.characters.iter().map(|character| character.id).collect();
        for node in &self.nodes {
            if !ids.insert(node.id) {
                report(DiagnosticKind::DuplicateNodeId, Some(node.id), None);
            }
        }
        match self.nodes.iter().filter(|node| node.kind == NodeKind::TitlePage).count() {
            0 => report(DiagnosticKind::MissingTitlePage, None, None),
            1 => (),
            _ => report(DiagnosticKind::MultipleTitlePages, None, None),
        }
        for node in &self.nodes {
            if node.kind == NodeKind::Dialogue {
                if node.dialogue_lines.is_empty() && node.speaker_id.is_some_and(|id| !characters.contains(&id)) {
                    report(DiagnosticKind::InvalidSpeaker, Some(node.id), node.speaker_id);
                }
                for line in &node.dialogue_lines {
                    if line.speaker_id.is_some_and(|id| !characters.contains(&id)) {
                        report(DiagnosticKind::InvalidSpeaker, Some(node.id), line.speaker_id);
                    }
                }
            }
            if node.kind == NodeKind::Jump {
                match node.redirect_target {
                    None => report(DiagnosticKind::MissingJumpTarget, Some(node.id), None),
                    Some(target) if !ids.contains(&target) => report(DiagnosticKind::DanglingJumpTarget, Some(node.id), Some(target)),
                    _ => (),
                }
                if !node.outputs.is_empty() {
                    report(DiagnosticKind::JumpHasOutputs, Some(node.id), None);
                }
            } else if let Some(target) = node.redirect_target.filter(|target| !ids.contains(target)) {
                report(DiagnosticKind::DanglingRedirect, Some(node.id), Some(target));
            }
            for change in &node.state_changes {
                if !characters.contains(&change.character_id) {
                    report(DiagnosticKind::InvalidCharacterReference, Some(node.id), Some(change.character_id));
                }
            }
            for port in &node.outputs {
                if !port.target.is_some_and(|target| ids.contains(&target)) {
                    report(DiagnosticKind::DanglingPort, Some(node.id), Some(port.id));
                }
            }
        }
        if self.next_id <= self.max_graph_id() {
            report(DiagnosticKind::NextIdUnderflow, None, Some(self.next_id));
        }
        if self.next_character_id <= self.max_character_id() {
            report(DiagnosticKind::NextCharacterIdUnderflow, None, Some(self.next_character_id));
        }
        diagnostics
    }

    pub fn repair(&mut self) {
        self.next_id = self.next_id.max(self.max_graph_id().saturating_add(1));
        self.next_character_id = self.next_character_id.max(self.max_character_id().saturating_add(1)).max(first_character_id());
        let option_ids: HashSet<u64> = self.nodes.iter().filter(|node| node.kind == NodeKind::Option).map(|node| node.id).collect();
        for node in &mut self.nodes {
            if !node.width.is_finite() || node.width <= 0.0 {
                node.width = default_node_width();
            }
            if node.kind == NodeKind::Choice {
                if let Some(option_id) = node.primary_option_id {
                    let valid = node.outputs.iter().filter_map(|port| port.target).any(|target| target == option_id && option_ids.contains(&target));
                    if !valid {
                        node.primary_option_id = None;
                    }
                }
            } else {
                node.primary_option_id = None;
            }
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id = self.next_id.saturating_add(1);
        id
    }

    pub fn hidden_in_reading_mode(&self) -> HashSet<u64> {
        let index_by_id: HashMap<u64, usize> = self.nodes.iter().enumerate().map(|(index, node)| (node.id, index)).collect();
        let mut reachable = HashSet::new();
        let incoming: HashSet<u64> = self.nodes.iter().flat_map(|n| n.outputs.iter().filter_map(|p| p.target).chain(n.redirect_target)).collect();
        let mut queue: VecDeque<u64> = self
            .nodes
            .iter()
            .filter(|n| {
                !matches!(n.kind, NodeKind::Quest | NodeKind::Todo | NodeKind::Comment | NodeKind::Material | NodeKind::Drawing)
                    && !incoming.contains(&n.id)
            })
            .map(|n| n.id)
            .collect();
        while let Some(id) = queue.pop_front() {
            if !reachable.insert(id) {
                continue;
            }
            if let Some(&index) = index_by_id.get(&id) {
                let node = &self.nodes[index];
                for target in node.outputs.iter().filter_map(|p| p.target).chain(node.redirect_target) {
                    if index_by_id.get(&target).is_some_and(|&target_index| {
                        !matches!(
                            self.nodes[target_index].kind,
                            NodeKind::Quest | NodeKind::Todo | NodeKind::Comment | NodeKind::Material | NodeKind::Drawing
                        )
                    }) {
                        queue.push_back(target);
                    }
                }
            }
        }
        self.nodes.iter().filter(|n| !reachable.contains(&n.id)).map(|n| n.id).collect()
    }
}

#[cfg(test)]
mod chronicle_tests {
    use super::*;

    #[test]
    fn multiline_dialogue_round_trips_and_validates_each_speaker() {
        let mut project = LoreCraftProject::new_empty("Story");
        let speaker = project.add_character(Character { name: "Alex".into(), ..Default::default() });
        let id = project.add_node(NodeKind::Dialogue, "Conversation", [0.0, 0.0]);
        project.node_mut(id).unwrap().dialogue_lines =
            vec![DialogueLine { speaker_id: Some(speaker), text: "Hello".into() }, DialogueLine { speaker_id: None, text: "Welcome".into() }];
        let json = serde_json::to_string(&project).unwrap();
        let mut loaded = crate::storage::parse_project(&json).unwrap();
        assert_eq!(loaded.node(id).unwrap().dialogue_lines, project.node(id).unwrap().dialogue_lines);
        assert!(loaded.validate().is_empty());
        loaded.node_mut(id).unwrap().dialogue_lines[1].speaker_id = Some(999);
        assert!(loaded.validate().iter().any(|d| d.kind == DiagnosticKind::InvalidSpeaker && d.related_id == Some(999)));
        loaded.delete_character(speaker);
        assert_eq!(loaded.node(id).unwrap().dialogue_lines[0].speaker_id, None);
    }

    #[test]
    fn legacy_v2_dialogue_can_be_read_and_edited_as_a_line() {
        let project =
            crate::storage::parse_project(r#"{"version":2,"nodes":[{"id":1,"kind":"Dialogue","speaker_id":7,"content":"Hello"}]}"#).unwrap();
        let mut node = project.nodes[0].clone();
        assert_eq!(node.dialogue_line(0).unwrap().text, "Hello");
        assert_eq!(node.dialogue_line(0).unwrap().speaker_id, Some(7));
        node.prepare_dialogue_edit();
        assert_eq!(node.dialogue_lines[0].text, "Hello");
        node.dialogue_lines.clear();
        assert_eq!(node.dialogue_line_count(), 0);
    }

    #[test]
    fn non_dialogue_node_never_exposes_stale_dialogue_lines() {
        let mut node = GraphNode::new(5, NodeKind::Dialogue, "Line");
        node.dialogue_lines.push(DialogueLine { speaker_id: None, text: "Hello".into() });
        assert_eq!(node.dialogue_line_count(), 1);
        node.kind = NodeKind::Chapter;
        assert_eq!(node.dialogue_line_count(), 0);
        assert!(node.dialogue_line(0).is_none());
        assert_eq!(node.story_text().as_ref(), "");
    }

    #[test]
    fn dialogue_round_trip_and_speaker_validation() {
        let mut project = LoreCraftProject::new_empty("Story");
        let speaker = project.add_character(Character { name: "Alex".into(), ..Default::default() });
        let dialogue = project.add_node(NodeKind::Dialogue, "Line", [0.0, 0.0]);
        let line = project.node_mut(dialogue).unwrap();
        line.content = "Hello".into();
        line.speaker_id = Some(speaker);
        let json = serde_json::to_string(&project).unwrap();
        let loaded = crate::storage::parse_project(&json).unwrap();
        assert_eq!(loaded.node(dialogue).unwrap().kind, NodeKind::Dialogue);
        assert_eq!(loaded.node(dialogue).unwrap().speaker_id, Some(speaker));
        assert_eq!(loaded.node(dialogue).unwrap().content, "Hello");
        assert!(loaded.validate().is_empty());
        project.node_mut(dialogue).unwrap().speaker_id = Some(999);
        assert!(project.validate().iter().any(|d| d.kind == DiagnosticKind::InvalidSpeaker && d.node_id == Some(dialogue)));
        project.node_mut(dialogue).unwrap().speaker_id = Some(speaker);
        project.delete_character(speaker);
        assert_eq!(project.node(dialogue).unwrap().speaker_id, None);
    }

    #[test]
    fn jump_requires_a_target_and_has_no_output_slots() {
        let mut project = LoreCraftProject::new_empty("Story");
        let jump = project.add_node(NodeKind::Jump, "Jump", [0.0, 0.0]);
        assert!(project.validate().iter().any(|d| d.kind == DiagnosticKind::MissingJumpTarget));
        project.node_mut(jump).unwrap().redirect_target = Some(999);
        assert!(project.validate().iter().any(|d| d.kind == DiagnosticKind::DanglingJumpTarget));
        project.node_mut(jump).unwrap().redirect_target = Some(project.nodes[0].id);
        assert!(project.validate().is_empty());
        assert!(project.add_typed_branch(jump, NodeKind::Scene, 300.0, "Branch", "Scene").is_none());
        project.add_output(jump);
        assert!(project.node(jump).unwrap().outputs.is_empty());
    }

    #[test]
    fn validation_reserves_node_port_and_character_ids() {
        let mut project = LoreCraftProject::new_empty("test");
        project.nodes[0].outputs[0].id = 500;
        project.next_id = 20;
        project.repair();
        assert!(project.next_id > project.nodes[0].outputs[0].id);
        let previous = project.next_id;
        project.repair();
        assert_eq!(project.next_id, previous);
    }

    #[test]
    fn deleting_character_clears_changes_without_reusing_id() {
        use crate::characters::{StateChange, StateOp};
        let mut project = LoreCraftProject::new_empty("test");
        let character = Character {
            id: 0,
            name: "Ada".into(),
            role: String::new(),
            age: String::new(),
            color: [0; 3],
            vars: Vec::new(),
            icon: None,
            icon_hidden: false,
        };
        let id = project.add_character(character.clone());
        let other = project.add_character(character.clone());
        for character_id in [id, other] {
            project.nodes[0].state_changes.push(StateChange { character_id, key: "mood".into(), op: StateOp::Set, value: "calm".into() });
        }
        project.delete_character(id);
        assert!(project.nodes[0].state_changes.iter().all(|change| change.character_id != id));
        assert!(project.nodes[0].state_changes.iter().any(|change| change.character_id == other));
        assert!(project.add_character(character) > other);
    }

    #[test]
    fn new_empty_starts_with_title_page_connected_to_scene() {
        let project = LoreCraftProject::new_empty("Example");
        assert_eq!(project.nodes[0].kind, NodeKind::TitlePage);
        assert_eq!(project.nodes[0].title_page.as_ref().map(|meta| meta.title.as_str()), Some("Example"));
        let scene_id = project.nodes[0].outputs[0].target;
        assert_eq!(scene_id.and_then(|id| project.node(id)).map(|node| node.title.as_str()), Some("Scene 1"));
    }

    #[test]
    fn todo_is_hidden_in_reading_mode() {
        let mut project = LoreCraftProject::new_empty("Example");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap_or(0);
        let todo = project.add_typed_branch(scene, NodeKind::Todo, 300.0, "Branch", "TODO").unwrap_or(0);
        assert!(project.hidden_in_reading_mode().contains(&todo));
    }

    #[test]
    fn state_remains_visible_in_reading_mode() {
        let mut project = LoreCraftProject::new_empty("Example");
        let state = project.add_node(NodeKind::State, "State", [0.0, 0.0]);
        assert!(!project.hidden_in_reading_mode().contains(&state));
    }

    #[test]
    fn old_dialogue_kind_deserializes_as_choice() {
        let project = crate::storage::parse_project(r#"{"version":1,"nodes":[{"kind":"Dialogue"}]}"#).unwrap();
        assert_eq!(project.nodes[0].kind, NodeKind::Choice);
    }

    #[test]
    fn validation_reports_broken_links_without_removing_ports() {
        use crate::characters::StateChange;
        let mut project = LoreCraftProject::new_empty("test");
        let duplicate = project.nodes[0].id;
        project.nodes[1].id = duplicate;
        project.nodes[0].redirect_target = Some(900);
        project.nodes[0].state_changes.push(StateChange { character_id: 800, ..Default::default() });
        project.nodes[0].outputs[0].target = Some(901);
        project.next_id = 0;
        project.next_character_id = 0;
        let diagnostics = project.validate();
        for kind in [
            DiagnosticKind::DuplicateNodeId,
            DiagnosticKind::DanglingRedirect,
            DiagnosticKind::InvalidCharacterReference,
            DiagnosticKind::DanglingPort,
            DiagnosticKind::NextIdUnderflow,
            DiagnosticKind::NextCharacterIdUnderflow,
        ] {
            assert!(diagnostics.iter().any(|diagnostic| diagnostic.kind == kind));
        }
        let ports = project.nodes[0].outputs.clone();
        project.repair();
        assert_eq!(project.nodes[0].outputs, ports);
        assert!(project.next_id > project.max_graph_id());
        assert!(project.next_character_id > 800);
    }

    #[test]
    fn legacy_comment_note_fields_still_round_trip_without_a_component_wing() {
        let mut project = crate::storage::parse_project(r#"{"version":2,"nodes":[{"id":1,"kind":"Scene"}]}"#).unwrap();
        let node = &mut project.nodes[0];
        assert_eq!(node.comment_note, None);
        assert!(!node.comment_hidden);
        assert_eq!(node.comment_author, None);
        assert_eq!(node.comment_created_at, None);
        node.comment_note = Some("Reviewer note".into());
        node.comment_hidden = true;
        assert!(!node.has_left_wing(false));
        assert!(!node.has_right_wing(false));
        let json = serde_json::to_string(&project).unwrap();
        let loaded = crate::storage::parse_project(&json).unwrap();
        assert_eq!(loaded.nodes[0].comment_note.as_deref(), Some("Reviewer note"));
        assert!(loaded.nodes[0].comment_hidden);
        assert_eq!(loaded.nodes[0].comment_author, None);
        assert_eq!(loaded.nodes[0].comment_created_at, None);
    }

    #[test]
    fn comment_is_an_attached_node_round_trips_and_hides_in_reading_mode() {
        assert!(NodeKind::Comment.is_attached());
        assert!(!NodeKind::Comment.is_spine());
        let mut project = LoreCraftProject::new_empty("Example");
        let comment = project.add_node(NodeKind::Comment, "Review", [0.0, 0.0]);
        let node = project.node_mut(comment).unwrap();
        node.content = "Reviewer asks for foreshadowing".into();
        node.comment_author = Some("Ada".into());
        node.comment_created_at = Some("2025-02-03".into());
        let json = serde_json::to_string(&project).unwrap();
        let loaded = crate::storage::parse_project(&json).unwrap();
        let loaded_comment = loaded.node(comment).unwrap();
        assert_eq!(loaded_comment.kind, NodeKind::Comment);
        assert_eq!(loaded_comment.comment_author.as_deref(), Some("Ada"));
        assert_eq!(loaded_comment.comment_created_at.as_deref(), Some("2025-02-03"));
        assert!(project.hidden_in_reading_mode().contains(&comment));
    }

    #[test]
    fn legacy_save_without_comment_author_or_date_loads() {
        let project = crate::storage::parse_project(r#"{"version":2,"nodes":[{"id":1,"kind":"Comment","title":"Note"}]}"#).unwrap();
        assert_eq!(project.nodes[0].comment_author, None);
        assert_eq!(project.nodes[0].comment_created_at, None);
    }

    #[test]
    fn material_node_round_trips_and_parses_legacy_defaults() {
        assert!(NodeKind::Material.is_attached());
        assert!(!NodeKind::Material.is_spine());
        assert!(!NodeKind::Material.is_terminal());
        let mut project = LoreCraftProject::new_empty("Example");
        let material = project.add_node(NodeKind::Material, "Concept Art", [0.0, 0.0]);
        let node = project.node_mut(material).unwrap();
        node.material_path = Some("Example_assets/cover.png".into());
        node.material_kind = Some(MaterialKind::Image);
        let json = serde_json::to_string(&project).unwrap();
        let loaded = crate::storage::parse_project(&json).unwrap();
        let loaded_node = loaded.node(material).unwrap();
        assert_eq!(loaded_node.kind, NodeKind::Material);
        assert_eq!(loaded_node.material_path.as_deref(), Some("Example_assets/cover.png"));
        assert_eq!(loaded_node.material_kind, Some(MaterialKind::Image));
        assert!(loaded.hidden_in_reading_mode().contains(&material));
        let legacy = crate::storage::parse_project(r#"{"version":2,"nodes":[{"id":1,"kind":"Material","title":"Ref"}]}"#).unwrap();
        assert_eq!(legacy.nodes[0].material_path, None);
        assert_eq!(legacy.nodes[0].material_kind, None);
    }

    #[test]
    fn infer_material_kind_uses_extension_case_insensitively() {
        for path in ["art.png", "photo.JPG", "scan.jpeg", "anim.webp", "sprite.bmp", "loop.gif", "dir/with.dot/img.PNG"] {
            assert_eq!(infer_material_kind(path), MaterialKind::Image, "{path}");
        }
        for path in ["theme.wav", "theme.MP3", "voice.ogg", "master.flac"] {
            assert_eq!(infer_material_kind(path), MaterialKind::Audio, "{path}");
        }
        for path in ["notes.txt", "board.storyboard", "no_extension", "", "cue.m4a"] {
            assert_eq!(infer_material_kind(path), MaterialKind::Other, "{path}");
        }
    }

    #[test]
    fn drawing_node_round_trips_strokes_and_legacy_defaults_empty() {
        assert!(NodeKind::Drawing.is_attached());
        assert!(!NodeKind::Drawing.is_spine());
        assert!(!NodeKind::Drawing.is_terminal());
        let mut project = LoreCraftProject::new_empty("Example");
        let drawing = project.add_node(NodeKind::Drawing, "Sketch", [0.0, 0.0]);
        let node = project.node_mut(drawing).unwrap();
        node.drawing_strokes = vec![
            DrawingStroke { color: [30, 30, 30, 255], width: 3.5, points: vec![[0.0, 0.0], [0.5, 0.25], [1.0, 1.0]] },
            DrawingStroke { color: [200, 40, 40, 255], width: 5.0, points: vec![[0.2, 0.8], [0.7, 0.1]] },
        ];
        let json = serde_json::to_string(&project).unwrap();
        let loaded = crate::storage::parse_project(&json).unwrap();
        let loaded_node = loaded.node(drawing).unwrap();
        assert_eq!(loaded_node.kind, NodeKind::Drawing);
        assert_eq!(loaded_node.drawing_strokes, project.node(drawing).unwrap().drawing_strokes);
        assert!(loaded.hidden_in_reading_mode().contains(&drawing));
        let legacy = crate::storage::parse_project(r#"{"version":2,"nodes":[{"id":1,"kind":"Drawing","title":"Sketch"}]}"#).unwrap();
        assert_eq!(legacy.nodes[0].kind, NodeKind::Drawing);
        assert!(legacy.nodes[0].drawing_strokes.is_empty());
    }

    #[test]
    fn primary_option_id_legacy_defaults_and_clears_deleted_target_on_repair() {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes[1].id;
        let choice = project.add_typed_branch(parent, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let options: Vec<u64> = project.node(choice).unwrap().outputs.iter().filter_map(|port| port.target).collect();
        let legacy: GraphNode = serde_json::from_str(r#"{"id":9,"kind":"Choice","title":"Choice"}"#).unwrap();
        assert_eq!(legacy.primary_option_id, None);
        assert!(!serde_json::to_string(&legacy).unwrap().contains("primary_option_id"));

        project.node_mut(choice).unwrap().primary_option_id = Some(options[0]);
        let json = serde_json::to_string(&project).unwrap();
        assert!(json.contains("primary_option_id"));
        let mut loaded = crate::storage::parse_project(&json).unwrap();
        assert_eq!(loaded.node(choice).unwrap().primary_option_id, Some(options[0]));

        loaded.nodes.retain(|node| node.id != options[0]);
        loaded.repair();
        assert_eq!(loaded.node(choice).unwrap().primary_option_id, None);

        project.node_mut(choice).unwrap().primary_option_id = Some(options[0]);
        assert!(project.delete_node(options[0]));
        project.repair();
        assert_eq!(project.node(choice).unwrap().primary_option_id, None);
    }

    #[test]
    fn choice_branch_creates_two_default_options() {
        let mut project = LoreCraftProject::new_empty("Example");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap_or(0);
        let choice = project.add_typed_branch(scene, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap_or(0);
        let count = project
            .node(choice)
            .map(|node| {
                node.outputs
                    .iter()
                    .filter_map(|port| port.target)
                    .filter(|id| project.node(*id).is_some_and(|child| child.kind == NodeKind::Option && child.option_mode == OptionMode::Merge))
                    .count()
            })
            .unwrap_or(0);
        assert_eq!(count, 2);
    }

    #[test]
    fn drawing_stroke_world_offsets_do_not_change_when_parent_resizes() {
        let mut project = LoreCraftProject::new_empty("Example");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap();
        let drawing = project.add_typed_branch(parent, NodeKind::Drawing, 300.0, "Sketch", "Sketch").unwrap();
        let stroke = DrawingStroke { color: [30, 32, 36, 255], width: 4.0, points: vec![[-20.0, 12.0], [80.0, 140.0]] };
        project.node_mut(drawing).unwrap().drawing_strokes.push(stroke.clone());
        project.node_mut(parent).unwrap().pos = [120.0, 45.0];
        let before: Vec<_> = project.node(drawing).unwrap().drawing_strokes.iter().flat_map(|stroke| stroke.world_points([120.0, 45.0])).collect();
        project.node_mut(parent).unwrap().width = 720.0;
        project.node_mut(parent).unwrap().content = "Expanded parent height\nwith several lines\nfor a taller card".into();
        let after: Vec<_> = project.node(drawing).unwrap().drawing_strokes.iter().flat_map(|stroke| stroke.world_points([120.0, 45.0])).collect();
        assert_eq!(before, after);
        assert_eq!(project.node(drawing).unwrap().drawing_strokes[0].points, stroke.points);
    }

    #[test]
    fn neutral_ink_adapts_between_dark_and_paper_while_accents_stay_unchanged() {
        let dark_ink = [30, 32, 36, 255];
        let light_ink = [245, 245, 245, 255];
        let resolved_dark_ink = resolve_drawing_ink(dark_ink, false);
        assert!(resolved_dark_ink[0] > 200 && resolved_dark_ink[1] > 200 && resolved_dark_ink[2] > 200);
        let resolved_light_ink = resolve_drawing_ink(light_ink, true);
        assert!(resolved_light_ink[0] < 80 && resolved_light_ink[1] < 80 && resolved_light_ink[2] < 80);
        for accent in [[214, 62, 62, 255], [58, 120, 214, 255], [52, 168, 110, 255], [224, 164, 58, 255]] {
            assert_eq!(resolve_drawing_ink(accent, false), accent);
            assert_eq!(resolve_drawing_ink(accent, true), accent);
        }
    }

    #[test]
    fn workspace_profile_defaults_to_game_for_legacy_files() {
        let legacy = crate::storage::parse_project(r#"{"version":2,"nodes":[{"id":1,"kind":"TitlePage"}]}"#).unwrap();
        assert_eq!(legacy.profile, WorkspaceProfile::Game);
        assert_eq!(LoreCraftProject::new_empty("Story").profile, WorkspaceProfile::Game);
    }

    #[test]
    fn workspace_profile_round_trips_through_serde() {
        for profile in [WorkspaceProfile::Game, WorkspaceProfile::Screenplay, WorkspaceProfile::Novel] {
            let mut project = LoreCraftProject::new_empty("Story");
            project.profile = profile;
            let json = serde_json::to_string(&project).unwrap();
            let loaded = crate::storage::parse_project(&json).unwrap();
            assert_eq!(loaded.profile, profile);
        }
    }

    #[test]
    fn profile_capabilities_match_design() {
        let game = WorkspaceProfile::Game.capabilities();
        assert_eq!(game.default_export_format, "engine-json");
        assert!(!game.starts_in_flow);
        assert_eq!(game.preferred_node_kinds, &NodeKind::ALL);

        let screenplay = WorkspaceProfile::Screenplay.capabilities();
        assert_eq!(screenplay.default_export_format, "fountain");
        assert!(screenplay.starts_in_flow);
        assert_eq!(
            screenplay.preferred_node_kinds,
            &[NodeKind::Chapter, NodeKind::Scene, NodeKind::Dialogue, NodeKind::Comment, NodeKind::Material, NodeKind::Drawing]
        );

        let novel = WorkspaceProfile::Novel.capabilities();
        assert_eq!(novel.default_export_format, "markdown");
        assert!(novel.starts_in_flow);
        assert_eq!(
            novel.preferred_node_kinds,
            &[NodeKind::Chapter, NodeKind::Scene, NodeKind::Dialogue, NodeKind::Comment, NodeKind::Material, NodeKind::Drawing]
        );
    }

    #[test]
    fn story_variables_round_trip_and_legacy_json_defaults_empty() {
        let mut project = LoreCraftProject::new_empty("Vars");
        let empty_json = serde_json::to_string(&project).unwrap();
        assert!(!empty_json.contains("variables"));
        let reloaded_empty = crate::storage::parse_project(&empty_json).unwrap();
        assert!(reloaded_empty.variables.is_empty());

        project.variables.push(StoryVariable {
            id: 1,
            name: "has_sword".into(),
            kind: VariableKind::Bool,
            default_value: "true".into(),
            description: "Player owns the sword".into(),
        });
        project.variables.push(StoryVariable {
            id: 2,
            name: "gold".into(),
            kind: VariableKind::Int,
            default_value: "10".into(),
            description: String::new(),
        });
        project.variables.push(StoryVariable {
            id: 3,
            name: "title".into(),
            kind: VariableKind::String,
            default_value: "Hero".into(),
            description: "Display name".into(),
        });
        let json = serde_json::to_string(&project).unwrap();
        let loaded = crate::storage::parse_project(&json).unwrap();
        assert_eq!(loaded.variables, project.variables);
        assert_eq!(loaded.variables[1].kind, VariableKind::Int);
        assert_eq!(loaded.variables[2].kind, VariableKind::String);

        let legacy = crate::storage::parse_project(r#"{"version":2,"nodes":[{"id":1,"kind":"TitlePage"}]}"#).unwrap();
        assert!(legacy.variables.is_empty());
    }

    #[test]
    fn linear_chapters_and_scenes_validate_cleanly_for_all_profiles() {
        for profile in [WorkspaceProfile::Game, WorkspaceProfile::Screenplay, WorkspaceProfile::Novel] {
            let mut project = LoreCraftProject::new_empty("Linear");
            project.profile = profile;
            let title = project.nodes[0].id;
            let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter").unwrap();
            let scene_one = project.add_typed_branch(chapter, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
            let scene_two = project.add_typed_branch(scene_one, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
            assert!(project.node(scene_two).is_some());
            assert!(project.validate().is_empty(), "linear project must validate for {profile:?}");
        }
    }
}
