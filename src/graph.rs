use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
pub enum NodeKind {
    Scene,
    Quest,
    Dialogue,
    Lore,
}

impl Default for NodeKind {
    fn default() -> Self {
        NodeKind::Scene
    }
}

impl NodeKind {
    pub const ALL: [NodeKind; 4] = [
        NodeKind::Scene,
        NodeKind::Quest,
        NodeKind::Dialogue,
        NodeKind::Lore,
    ];

    pub fn label(self) -> &'static str {
        match self {
            NodeKind::Scene => "Сцена",
            NodeKind::Quest => "Квест",
            NodeKind::Dialogue => "Диалог",
            NodeKind::Lore => "Лор",
        }
    }

    pub fn color(self) -> eframe::egui::Color32 {
        match self {
            NodeKind::Scene => eframe::egui::Color32::from_rgb(0, 128, 255),
            NodeKind::Quest => eframe::egui::Color32::from_rgb(0, 196, 154),
            NodeKind::Dialogue => eframe::egui::Color32::from_rgb(155, 107, 255),
            NodeKind::Lore => eframe::egui::Color32::from_rgb(229, 169, 60),
        }
    }
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct OutputPort {
    #[serde(default)]
    pub id: u64,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub target: Option<u64>,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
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
        let mut project = Self {
            version: 1,
            project_name: name.to_string(),
            nodes: Vec::new(),
            next_id: 1,
            // Стартовый узел примерно в центре холста при окне 1080x720
            // (левая панель ~240px, верхняя ~40px).
            pan: [270.0, 210.0],
            zoom: 1.0,
        };
        project.add_node(NodeKind::Scene, "Сцена 1", [0.0, 0.0]);
        project
    }

    pub fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    pub fn node(&self, id: u64) -> Option<&GraphNode> {
        self.nodes.iter().find(|n| n.id == id)
    }

    pub fn node_mut(&mut self, id: u64) -> Option<&mut GraphNode> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }

    pub fn add_node(&mut self, kind: NodeKind, title: &str, pos: [f32; 2]) -> u64 {
        let id = self.alloc_id();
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

    /// Создаёт выход у источника и новый узел ниже, сразу соединяет их.
    /// Возвращает id нового узла.
    pub fn add_branch(&mut self, source_id: u64, below_offset: f32) -> Option<u64> {
        let source = self.node(source_id)?;
        let num = source.outputs.len() + 1;
        let new_pos = [source.pos[0], source.pos[1] + below_offset];
        let kind = source.kind;
        let port_id = self.alloc_id();
        let new_id = self.alloc_id();
        if let Some(src) = self.node_mut(source_id) {
            src.outputs.push(OutputPort {
                id: port_id,
                label: format!("Ветка {}", num),
                target: Some(new_id),
            });
        }
        self.nodes.push(GraphNode {
            id: new_id,
            kind,
            title: format!("Сцена {}", self.nodes.len() + 1),
            content: String::new(),
            pos: new_pos,
            outputs: Vec::new(),
        });
        Some(new_id)
    }

    /// Добавляет неподключенный выход к узлу. Возвращает id порта.
    pub fn add_output(&mut self, node_id: u64) -> Option<u64> {
        let num = self.node(node_id)?.outputs.len() + 1;
        let port_id = self.alloc_id();
        let node = self.node_mut(node_id)?;
        node.outputs.push(OutputPort {
            id: port_id,
            label: format!("Выход {}", num),
            target: None,
        });
        Some(port_id)
    }

    /// Подключает порт к целевому узлу (если оба существуют).
    pub fn connect(&mut self, source_id: u64, port_id: u64, target_id: u64) -> bool {
        if self.node(target_id).is_none() {
            return false;
        }
        let Some(src) = self.node_mut(source_id) else {
            return false;
        };
        let Some(port) = src.outputs.iter_mut().find(|p| p.id == port_id) else {
            return false;
        };
        port.target = Some(target_id);
        true
    }

    /// Заполняет пропущенные/битые поля после загрузки старых файлов.
    pub fn ensure_valid(&mut self) {
        if self.version == 0 {
            self.version = 1;
        }
        // NaN нельзя поймать проверкой <= 0.0 — zoom обязан быть конечным и в диапазоне UI.
        if !self.zoom.is_finite() || self.zoom <= 0.0 {
            self.zoom = 1.0;
        } else {
            self.zoom = self.zoom.clamp(0.4, 1.8);
        }
        if !self.pan[0].is_finite() || !self.pan[1].is_finite() {
            self.pan = [0.0, 0.0];
        }
        let max_id = self
            .nodes
            .iter()
            .flat_map(|n| std::iter::once(n.id).chain(n.outputs.iter().map(|p| p.id)))
            .max()
            .unwrap_or(0);
        if self.next_id <= max_id {
            self.next_id = max_id + 1;
        }
        if self.nodes.is_empty() {
            let id = self.alloc_id();
            self.nodes.push(GraphNode {
                id,
                kind: NodeKind::Scene,
                title: "Сцена 1".to_string(),
                content: String::new(),
                pos: [0.0, 0.0],
                outputs: Vec::new(),
            });
        }
    }
}
