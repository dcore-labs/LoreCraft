use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub outputs: Vec<OutputPort>,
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
                outputs: Vec::new(),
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
            outputs: Vec::new(),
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

    pub fn add_branch(
        &mut self,
        src: u64,
        below: f32,
        branch_word: &str,
        scene_word: &str,
    ) -> Option<u64> {
        self.add_branch_with_labels(src, below, branch_word, scene_word)
    }

    pub fn add_branch_with_labels(
        &mut self,
        src: u64,
        below: f32,
        branch_word: &str,
        scene_word: &str,
    ) -> Option<u64> {
        self.add_typed_branch(src, NodeKind::Scene, below, branch_word, scene_word)
    }

    pub fn add_typed_branch(
        &mut self,
        src: u64,
        kind: NodeKind,
        below: f32,
        branch_word: &str,
        title_word: &str,
    ) -> Option<u64> {
        let pos = self.nodes.iter().find(|n| n.id == src)?.pos;
        let title = if kind == NodeKind::Scene {
            self.next_node_title(title_word)
        } else {
            format!("{} {}", title_word, self.next_id)
        };
        let new_id = self.alloc_id();
        let port_id = self.alloc_id();
        let offset_x = self
            .nodes
            .iter()
            .find(|n| n.id == src)
            .map(|n| n.outputs.len() as f32 * 300.0)
            .unwrap_or(0.0);
        if let Some(source) = self.nodes.iter_mut().find(|n| n.id == src) {
            let num = source.outputs.len() + 1;
            source.outputs.push(OutputPort {
                id: port_id,
                label: format!("{} {}", branch_word, num),
                target: Some(new_id),
            });
        }
        self.nodes.push(GraphNode {
            id: new_id,
            kind,
            title,
            content: String::new(),
            pos: [pos[0] + offset_x, pos[1] + below],
            outputs: Vec::new(),
        });
        Some(new_id)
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

    pub fn connect(&mut self, src_id: u64, port_id: u64, tid: u64) {
        if let Some(src) = self.nodes.iter_mut().find(|n| n.id == src_id) {
            if let Some(port) = src.outputs.iter_mut().find(|p| p.id == port_id) {
                port.target = Some(tid);
            }
        }
    }

    pub fn ensure_valid(&mut self) {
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
}
