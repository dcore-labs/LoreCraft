#[path = "graph_branches.rs"]
mod branches;
use crate::characters::{Character, StateChange};
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

pub fn default_node_width() -> f32 {
    240.0
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum NodeKind {
    TitlePage,
    #[default]
    Scene,
    Quest,
    #[serde(alias = "Dialogue")]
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
}

impl GraphNode {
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

#[derive(Serialize, Deserialize)]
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
}

impl LoreCraftProject {
    pub fn new_empty(name: &str) -> Self {
        Self {
            version: 1,
            project_name: name.to_string(),
            nodes: vec![GraphNode {
                id: 1,
                kind: NodeKind::TitlePage,
                title: name.to_string(),
                content: String::new(),
                location: String::new(),
                title_page: Some(TitlePageMeta { title: name.to_string(), ..Default::default() }),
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
                option_mode: Default::default(),
                redirect_target: None,
            }],
            next_id: 4,
            pan: [270.0, 210.0],
            zoom: 1.0,
            characters: Vec::new(),
        }
        .with_initial_scene()
    }

    fn with_initial_scene(mut self) -> Self {
        self.nodes.push(GraphNode {
            id: 2,
            kind: NodeKind::Scene,
            title: "Scene 1".to_string(),
            content: String::new(),
            location: String::new(),
            title_page: None,
            pos: [0.0, 300.0],
            width: default_node_width(),
            outputs: Vec::new(),
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
            state_changes: Vec::new(),
            option_mode: Default::default(),
            redirect_target: None,
        });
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
    pub fn add_character(&mut self, character: Character) {
        self.characters.push(character);
    }
    pub fn delete_character(&mut self, id: u64) {
        self.characters.retain(|character| character.id != id);
    }

    pub fn node_mut(&mut self, id: u64) -> Option<&mut GraphNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn add_node(&mut self, kind: NodeKind, title: &str, pos: [f32; 2]) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        self.nodes.push(GraphNode {
            id,
            kind,
            title: title.to_string(),
            content: String::new(),
            location: String::new(),
            title_page: None,
            pos,
            width: default_node_width(),
            outputs: Vec::new(),
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
            state_changes: Vec::new(),
            option_mode: Default::default(),
            redirect_target: None,
        });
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

    pub fn ensure_valid(&mut self) {
        for node in &mut self.nodes {
            if !node.width.is_finite() || node.width <= 0.0 {
                node.width = default_node_width();
            }
        }
        // Collect existing node ids
        let ids: Vec<u64> = self.nodes.iter().map(|n| n.id).collect();
        // Remove outputs targeting non-existent nodes
        for node in &mut self.nodes {
            node.outputs.retain(|p| p.target.is_some_and(|t| ids.contains(&t)));
        }
        // Ensure next_id is greater than all node ids
        if self.nodes.is_empty() {
            self.next_id = 1;
        } else {
            let max_id = self.nodes.iter().map(|n| n.id).max().unwrap_or(0);
            self.next_id = max_id + 1;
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
        let node: GraphNode = serde_json::from_str(r#"{"kind":"Dialogue"}"#).unwrap();
        assert_eq!(node.kind, NodeKind::Choice);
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
