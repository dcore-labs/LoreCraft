#[path = "graph_branches.rs"]
mod branches;
use serde::{Deserialize, Serialize};
use std::collections::{HashSet, VecDeque};

pub fn default_node_width() -> f32 {
    240.0
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
    Scene,
    Quest,
    Dialogue,
    Lore,
    End,
}

impl Default for NodeKind {
    fn default() -> Self {
        NodeKind::Scene
    }
}

impl NodeKind {
    pub const ALL: [NodeKind; 5] = [
        NodeKind::Scene,
        NodeKind::Quest,
        NodeKind::Dialogue,
        NodeKind::Lore,
        NodeKind::End,
    ];

    pub fn label(self, lang: crate::i18n::Lang) -> &'static str {
        match lang {
            crate::i18n::Lang::En => match self {
                NodeKind::Scene => "Scene",
                NodeKind::Quest => "Quest",
                NodeKind::Dialogue => "Dialogue",
                NodeKind::Lore => "Lore",
                NodeKind::End => "End",
            },
            crate::i18n::Lang::Ru => match self {
                NodeKind::Scene => "Сцена",
                NodeKind::Quest => "Квест",
                NodeKind::Dialogue => "Диалог",
                NodeKind::Lore => "Лор",
                NodeKind::End => "Конец",
            },
        }
    }

    pub fn color(self) -> eframe::egui::Color32 {
        match self {
            NodeKind::Scene => eframe::egui::Color32::from_rgb(0, 128, 255),
            NodeKind::Quest => eframe::egui::Color32::from_rgb(0, 196, 154),
            NodeKind::Dialogue => eframe::egui::Color32::from_rgb(155, 107, 255),
            NodeKind::Lore => eframe::egui::Color32::from_rgb(229, 169, 60),
            NodeKind::End => eframe::egui::Color32::from_rgb(240, 242, 245),
        }
    }

    pub fn header_text_color(&self) -> eframe::egui::Color32 {
        match self {
            NodeKind::Scene | NodeKind::Dialogue => eframe::egui::Color32::WHITE,
            NodeKind::Quest | NodeKind::Lore | NodeKind::End => {
                eframe::egui::Color32::from_rgb(18, 20, 24)
            }
        }
    }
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
}

impl GraphNode {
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
}

impl LoreCraftProject {
    pub fn new_empty(name: &str) -> Self {
        Self {
            version: 1,
            project_name: name.to_string(),
            nodes: vec![GraphNode {
                id: 1,
                kind: NodeKind::Scene,
                title: "Сцена 1".to_string(),
                content: String::new(),
                pos: [0.0, 0.0],
                width: default_node_width(),
                outputs: Vec::new(),
                lore_note: None,
                gameplay_note: None,
                reference_note: None,
                lore_hidden: false,
                gameplay_hidden: false,
                reference_hidden: false,
            }],
            next_id: 2,
            pan: [270.0, 210.0],
            zoom: 1.0,
        }
    }

    pub fn node(&self, id: u64) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == id)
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
            pos,
            width: default_node_width(),
            outputs: Vec::new(),
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
        });
        id
    }

    pub fn next_node_title(&self, scene_word: &str) -> String {
        let prefix = format!("{} ", scene_word);
        let next = self
            .nodes
            .iter()
            .filter_map(|node| node.title.strip_prefix(&prefix)?.parse::<u64>().ok())
            .max()
            .unwrap_or(0)
            + 1;
        format!("{} {}", scene_word, next)
    }

    #[allow(dead_code)]
    pub fn add_output(&mut self, src: u64) {
        let id = self.alloc_id();
        if let Some(node) = self.nodes.iter_mut().find(|n| n.id == src) {
            node.outputs.push(OutputPort {
                id,
                label: String::new(),
                target: None,
            });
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
            node.outputs
                .retain(|p| p.target.is_some_and(|t| ids.contains(&t)));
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
        let incoming: HashSet<u64> = self
            .nodes
            .iter()
            .flat_map(|n| n.outputs.iter().filter_map(|p| p.target))
            .collect();
        let mut queue: VecDeque<u64> = self
            .nodes
            .iter()
            .filter(|n| n.kind != NodeKind::Quest && !incoming.contains(&n.id))
            .map(|n| n.id)
            .collect();
        while let Some(id) = queue.pop_front() {
            if !reachable.insert(id) {
                continue;
            }
            if let Some(node) = self.node(id) {
                for target in node.outputs.iter().filter_map(|p| p.target) {
                    if self.node(target).is_some_and(|n| n.kind != NodeKind::Quest) {
                        queue.push_back(target);
                    }
                }
            }
        }
        self.nodes
            .iter()
            .filter(|n| !reachable.contains(&n.id))
            .map(|n| n.id)
            .collect()
    }
}
