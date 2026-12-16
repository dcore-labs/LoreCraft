use crate::graph::{GraphNode, LoreCraftProject, NodeKind, OutputPort};

impl LoreCraftProject {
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
            width: crate::graph::default_node_width(),
            outputs: Vec::new(),
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
        });
        Some(new_id)
    }

    #[allow(dead_code)]
    pub fn insert_scene_before_end(
        &mut self,
        src: u64,
        below: f32,
        branch_word: &str,
        scene_word: &str,
    ) -> Option<u64> {
        let source = self.node(src)?;
        if source.kind != NodeKind::Scene {
            return None;
        }
        let (port_id, end_id, end_kind) = source.outputs.iter().find_map(|port| {
            let target = self.node(port.target?)?;
            matches!(target.kind, NodeKind::Scene | NodeKind::End).then_some((
                port.id,
                target.id,
                target.kind,
            ))
        })?;
        if end_kind != NodeKind::End {
            return None;
        }
        let pos = source.pos;
        let id = self.alloc_id();
        let next_port = self.alloc_id();
        if let Some(source) = self.node_mut(src) {
            if let Some(port) = source.outputs.iter_mut().find(|port| port.id == port_id) {
                port.target = Some(id);
            }
        }
        self.nodes.push(GraphNode {
            id,
            kind: NodeKind::Scene,
            title: self.next_node_title(scene_word),
            content: String::new(),
            pos: [pos[0], pos[1] + below],
            width: crate::graph::default_node_width(),
            outputs: vec![OutputPort {
                id: next_port,
                label: format!("{} 1", branch_word),
                target: Some(end_id),
            }],
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
        });
        Some(id)
    }

    pub fn insert_scene_between(
        &mut self,
        src: u64,
        next_id: u64,
        below: f32,
        branch_word: &str,
        scene_word: &str,
    ) -> Option<u64> {
        let source = self.node(src)?;
        if source.kind != NodeKind::Scene {
            return None;
        }
        let port_id = source
            .outputs
            .iter()
            .find(|p| p.target == Some(next_id))?
            .id;
        if !matches!(self.node(next_id)?.kind, NodeKind::Scene | NodeKind::End) {
            return None;
        }
        let pos = source.pos;
        let title = self.next_node_title(scene_word);
        let id = self.alloc_id();
        let port = self.alloc_id();
        self.node_mut(src)?
            .outputs
            .iter_mut()
            .find(|p| p.id == port_id)?
            .target = Some(id);
        self.nodes.push(GraphNode {
            id,
            kind: NodeKind::Scene,
            title,
            content: String::new(),
            pos: [pos[0], pos[1] + below],
            width: crate::graph::default_node_width(),
            outputs: vec![OutputPort {
                id: port,
                label: format!("{} 1", branch_word),
                target: Some(next_id),
            }],
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
        });
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inserts_scene_between_scene_and_end() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes[0].id;
        let end = project
            .add_typed_branch(scene, NodeKind::End, 300.0, "Branch", "End")
            .unwrap();
        let inserted = project
            .insert_scene_before_end(scene, 250.0, "Branch", "Scene")
            .unwrap();
        let first_target = project.node(scene).unwrap().outputs[0].target;
        let second_target = project.node(inserted).unwrap().outputs[0].target;
        assert_eq!(first_target, Some(inserted));
        assert_eq!(second_target, Some(end));
    }
}
