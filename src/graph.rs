#[path = "graph_branches.rs"]
mod branches;
use crate::characters::{Character, StateChange};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet, VecDeque};

pub const PROJECT_VERSION: u32 = 1;

pub fn default_node_width() -> f32 {
    240.0
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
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
}

impl NodeKind {
    pub fn is_spine(self) -> bool {
        matches!(self, NodeKind::Scene | NodeKind::State | NodeKind::Chapter | NodeKind::Choice | NodeKind::End)
    }
    pub fn label(self, lang: crate::i18n::Lang) -> &'static str {
        match lang {
            crate::i18n::Lang::En => match self {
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
            },
            crate::i18n::Lang::Ru => match self {
                NodeKind::TitlePage => "Титульный лист",
                NodeKind::Scene => "Сцена",
                NodeKind::Quest => "Квест",
                NodeKind::Choice => "Выбор",
                NodeKind::Option => "Вариант",
                NodeKind::Todo => "TODO",
                NodeKind::Lore => "Лор",
                NodeKind::End => "Конец",
                NodeKind::State => "Состояние",
                NodeKind::Chapter => "Глава",
            },
        }
    }

    pub fn color(self) -> eframe::egui::Color32 {
        match self {
            NodeKind::TitlePage => eframe::egui::Color32::from_rgb(200, 205, 214),
            NodeKind::Todo => eframe::egui::Color32::from_rgb(245, 196, 48),
            NodeKind::Scene => eframe::egui::Color32::from_rgb(0, 128, 255),
            NodeKind::Quest => eframe::egui::Color32::from_rgb(0, 196, 154),
            NodeKind::Choice => eframe::egui::Color32::from_rgb(155, 107, 255),
            NodeKind::Option => eframe::egui::Color32::from_rgb(112, 132, 232),
            NodeKind::Lore => eframe::egui::Color32::from_rgb(229, 169, 60),
            NodeKind::End => eframe::egui::Color32::from_rgb(14, 15, 18),
            NodeKind::State => eframe::egui::Color32::from_rgb(232, 114, 72),
            NodeKind::Chapter => eframe::egui::Color32::from_rgb(78, 96, 178),
        }
    }

    pub fn header_text_color(&self) -> eframe::egui::Color32 {
        match self {
            NodeKind::Scene | NodeKind::Choice | NodeKind::Option | NodeKind::State | NodeKind::Chapter => eframe::egui::Color32::WHITE,
            NodeKind::TitlePage | NodeKind::Todo | NodeKind::Quest | NodeKind::Lore => eframe::egui::Color32::from_rgb(18, 20, 24),
            NodeKind::End => eframe::egui::Color32::WHITE,
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum OptionMode {
    #[default]
    Merge,
    Branch,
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
    pub lore_hidden: bool,
    #[serde(default)]
    pub gameplay_hidden: bool,
    #[serde(default)]
    pub reference_hidden: bool,
    #[serde(default)]
    pub state_changes: Vec<StateChange>,
    #[serde(default)]
    pub option_mode: OptionMode,
    #[serde(default)]
    pub redirect_target: Option<u64>,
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
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
            state_changes: Vec::new(),
            option_mode: OptionMode::default(),
            redirect_target: None,
            extra: BTreeMap::new(),
        }
    }

    pub fn is_title_page(&self) -> bool {
        self.kind == NodeKind::TitlePage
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

#[derive(Serialize, Deserialize, Clone, PartialEq)]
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
    #[serde(flatten, default, skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, serde_json::Value>,
}

fn first_character_id() -> u64 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiagnosticKind {
    DuplicateNodeId,
    DanglingRedirect,
    InvalidCharacterReference,
    MissingTitlePage,
    MultipleTitlePages,
    DanglingPort,
    NextIdUnderflow,
    NextCharacterIdUnderflow,
}

#[derive(Debug, Clone, PartialEq, Eq)]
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
            && self.next_id == other.next_id
            && self.characters == other.characters
            && self.extra == other.extra
            && self.nodes.len() == other.nodes.len()
            && self.nodes.iter().zip(&other.nodes).all(|(left, right)| {
                if left.pos == right.pos {
                    left == right
                } else {
                    let mut normalized = right.clone();
                    normalized.pos = left.pos;
                    left == &normalized
                }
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
    pub fn delete_character(&mut self, id: u64) {
        self.characters.retain(|character| character.id != id);
        for node in &mut self.nodes {
            node.state_changes.retain(|change| change.character_id != id);
        }
    }

    pub fn node_mut(&mut self, id: u64) -> Option<&mut GraphNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn add_node(&mut self, kind: NodeKind, title: &str, pos: [f32; 2]) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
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
            if let Some(target) = node.redirect_target.filter(|target| !ids.contains(target)) {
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
        for node in &mut self.nodes {
            if !node.width.is_finite() || node.width <= 0.0 {
                node.width = default_node_width();
            }
        }
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn hidden_in_reading_mode(&self) -> HashSet<u64> {
        let mut reachable = HashSet::new();
        let incoming: HashSet<u64> = self.nodes.iter().flat_map(|n| n.outputs.iter().filter_map(|p| p.target)).collect();
        let mut queue: VecDeque<u64> =
            self.nodes.iter().filter(|n| !matches!(n.kind, NodeKind::Quest | NodeKind::Todo) && !incoming.contains(&n.id)).map(|n| n.id).collect();
        while let Some(id) = queue.pop_front() {
            if !reachable.insert(id) {
                continue;
            }
            if let Some(node) = self.node(id) {
                for target in node.outputs.iter().filter_map(|p| p.target) {
                    if self.node(target).is_some_and(|n| !matches!(n.kind, NodeKind::Quest | NodeKind::Todo)) {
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
}
