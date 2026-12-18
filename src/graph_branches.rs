use crate::graph::{GraphNode, LoreCraftProject, NodeKind, OutputPort};

impl LoreCraftProject {
    pub fn spine_child(&self, node: &GraphNode, children: &[u64]) -> Option<u64> {
        let find = |predicate: &dyn Fn(&GraphNode) -> bool| children.iter().copied().find(|id| self.node(*id).is_some_and(predicate));
        if node.kind == NodeKind::Choice {
            find(&|child| child.kind == NodeKind::Option && child.option_mode == crate::graph::OptionMode::Merge)
                .or_else(|| find(&|child| child.kind == NodeKind::Option))
                .or_else(|| find(&|child| child.kind.is_spine()))
        } else {
            find(&|child| child.kind.is_spine() && child.kind != NodeKind::Choice).or_else(|| find(&|child| child.kind == NodeKind::Choice))
        }
    }

    pub fn can_delete_node(&self, id: u64) -> bool {
        let Some(node) = self.node(id) else {
            return false;
        };
        if !node.is_deletable() {
            return false;
        }
        if node.kind != NodeKind::Option {
            return true;
        }
        !self.nodes.iter().any(|parent| {
            parent.kind == NodeKind::Choice
                && parent.outputs.iter().any(|port| port.target == Some(id))
                && parent
                    .outputs
                    .iter()
                    .filter_map(|port| port.target)
                    .filter(|target| self.node(*target).is_some_and(|child| child.kind == NodeKind::Option))
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    <= 1
        })
    }

    pub fn delete_node(&mut self, id: u64) -> bool {
        if !self.can_delete_node(id) {
            return false;
        }
        let Some(node) = self.node(id) else {
            return false;
        };
        let kind = node.kind;
        let mut removed = std::collections::HashSet::from([id]);
        let mut continuations = Vec::new();
        if kind == NodeKind::Choice {
            for child in node.outputs.iter().filter_map(|port| port.target).filter_map(|target| self.node(target)) {
                if child.kind == NodeKind::Option {
                    removed.insert(child.id);
                    continuations.extend(
                        child
                            .outputs
                            .iter()
                            .filter_map(|port| port.target)
                            .filter(|target| self.node(*target).is_some_and(|next| next.kind != NodeKind::Option)),
                    );
                } else {
                    continuations.push(child.id);
                }
            }
        } else if kind.is_spine() {
            continuations.extend(
                node.outputs
                    .iter()
                    .filter_map(|port| port.target)
                    .filter(|target| self.node(*target).is_some_and(|next| next.kind.is_spine()))
                    .take(1),
            );
        }
        continuations.retain(|target| !removed.contains(target));
        let mut seen = std::collections::HashSet::new();
        continuations.retain(|target| seen.insert(*target));
        continuations.sort_by_key(|target| !self.node(*target).is_some_and(|node| node.kind.is_spine()));
        self.nodes.retain(|node| !removed.contains(&node.id));
        let mut extra_ports = Vec::new();
        for parent in &mut self.nodes {
            if parent.redirect_target.is_some_and(|target| removed.contains(&target)) {
                parent.redirect_target = None;
            }
            let mut reconnected = false;
            for port in &mut parent.outputs {
                if port.target == Some(id) && !reconnected && !continuations.is_empty() {
                    port.target = continuations.first().copied();
                    reconnected = true;
                } else if port.target.is_some_and(|target| removed.contains(&target)) {
                    port.target = None;
                }
            }
            if reconnected {
                extra_ports.push((parent.id, continuations.iter().skip(1).copied().collect::<Vec<_>>()));
            }
        }
        for (parent, targets) in extra_ports {
            for target in targets {
                let port_id = self.alloc_id();
                if let Some(node) = self.node_mut(parent) {
                    node.outputs.push(OutputPort { id: port_id, label: String::new(), target: Some(target) });
                }
            }
        }
        true
    }

    pub fn add_typed_branch(&mut self, src: u64, kind: NodeKind, below: f32, branch_word: &str, title_word: &str) -> Option<u64> {
        if self.node(src).is_some_and(|node| node.kind == NodeKind::TitlePage) && !matches!(kind, NodeKind::Scene | NodeKind::Chapter) {
            return None;
        }
        let pos = self.nodes.iter().find(|n| n.id == src)?.pos;
        let title = self.next_node_title(title_word);
        let new_id = self.alloc_id();
        let port_id = self.alloc_id();
        let offset_x = self.nodes.iter().find(|n| n.id == src).map(|n| n.outputs.len() as f32 * 300.0).unwrap_or(0.0);
        if let Some(source) = self.nodes.iter_mut().find(|n| n.id == src) {
            let num = source.outputs.len() + 1;
            source.outputs.push(OutputPort { id: port_id, label: format!("{} {}", branch_word, num), target: Some(new_id) });
        }
        self.nodes.push(GraphNode {
            id: new_id,
            kind,
            title,
            content: String::new(),
            location: String::new(),
            title_page: None,
            pos: [pos[0] + offset_x, pos[1] + below],
            width: crate::graph::default_node_width(),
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
        if kind == NodeKind::Choice {
            for index in 1..=2 {
                let option_id = self.add_typed_branch(new_id, NodeKind::Option, 180.0, branch_word, "Option")?;
                if let Some(option) = self.node_mut(option_id) {
                    option.title = format!("Option {index}");
                }
            }
        }
        Some(new_id)
    }

    #[allow(dead_code)]
    pub fn insert_scene_before_end(&mut self, src: u64, below: f32, branch_word: &str, scene_word: &str) -> Option<u64> {
        let source = self.node(src)?;
        if !source.kind.is_spine() || source.kind == NodeKind::End {
            return None;
        }
        let (port_id, end_id, end_kind) = source.outputs.iter().find_map(|port| {
            let target = self.node(port.target?)?;
            target.kind.is_spine().then_some((port.id, target.id, target.kind))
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
            location: String::new(),
            title_page: None,
            pos: [pos[0], pos[1] + below],
            width: crate::graph::default_node_width(),
            outputs: vec![OutputPort { id: next_port, label: format!("{} 1", branch_word), target: Some(end_id) }],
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
        Some(id)
    }

    pub fn insert_node_between(&mut self, src: u64, next_id: u64, kind: NodeKind, below: f32, branch_word: &str, title_word: &str) -> Option<u64> {
        if !matches!(kind, NodeKind::Scene | NodeKind::State | NodeKind::Chapter) {
            return None;
        }
        let source = self.node(src)?;
        if !(source.kind.is_spine() && source.kind != NodeKind::End
            || source.kind == NodeKind::TitlePage && matches!(kind, NodeKind::Scene | NodeKind::Chapter))
        {
            return None;
        }
        let port_id = source.outputs.iter().find(|p| p.target == Some(next_id))?.id;
        if !(self.node(next_id)?.kind.is_spine() || source.kind == NodeKind::Choice && self.node(next_id)?.kind == NodeKind::Option) {
            return None;
        }
        let pos = source.pos;
        let title = self.next_node_title(title_word);
        let id = self.alloc_id();
        let port = self.alloc_id();
        self.node_mut(src)?.outputs.iter_mut().find(|p| p.id == port_id)?.target = Some(id);
        self.nodes.push(GraphNode {
            id,
            kind,
            title,
            content: String::new(),
            location: String::new(),
            title_page: None,
            pos: [pos[0], pos[1] + below],
            width: crate::graph::default_node_width(),
            outputs: vec![OutputPort { id: port, label: format!("{} 1", branch_word), target: Some(next_id) }],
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
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn choice_project() -> (LoreCraftProject, u64, u64, Vec<u64>) {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap();
        let choice = project.add_typed_branch(parent, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let options = project.node(choice).unwrap().outputs.iter().filter_map(|port| port.target).collect();
        (project, parent, choice, options)
    }

    #[test]
    fn deleting_choice_removes_leaf_options() {
        let (mut project, parent, choice, options) = choice_project();
        assert!(project.delete_node(choice));
        assert!(project.node(choice).is_none());
        assert!(options.iter().all(|id| project.node(*id).is_none()));
        assert!(project.node(parent).unwrap().outputs.iter().all(|port| port.target != Some(choice)));
    }

    #[test]
    fn deleting_choice_reparents_downstream_nodes_and_supports_history() {
        let (mut project, parent, choice, options) = choice_project();
        let downstream: Vec<_> =
            options.iter().map(|option| project.add_typed_branch(*option, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap()).collect();
        let before = project.nodes.clone();
        let mut history = crate::history::HistoryState::new(&project.nodes, Some(choice), project.next_id);
        assert!(project.delete_node(choice));
        assert!(project.node(choice).is_none());
        assert!(options.iter().all(|id| project.node(*id).is_none()));
        for id in &downstream {
            assert!(project.node(*id).is_some());
            assert!(project.node(parent).unwrap().outputs.iter().any(|port| port.target == Some(*id)));
        }
        let after = project.nodes.clone();
        history.record(&project.nodes, Some(parent), project.next_id);
        assert_eq!(history.undo().unwrap().0, before);
        assert!(history.undo().is_none());
        assert_eq!(history.redo().unwrap().0, after);
    }

    #[test]
    fn orphaned_option_can_be_deleted() {
        let (mut project, _, choice, options) = choice_project();
        assert!(project.delete_node(options[0]));
        assert!(!project.can_delete_node(options[1]));
        let orphan = project.add_node(NodeKind::Option, "Orphan", [0.0, 0.0]);
        assert!(project.can_delete_node(orphan));
        assert!(project.delete_node(orphan));
        assert!(project.node(orphan).is_none());
        assert!(project.node(choice).is_some());
    }

    #[test]
    fn inserts_scene_between_scene_and_end() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let end = project.add_typed_branch(scene, NodeKind::End, 300.0, "Branch", "End").unwrap();
        let inserted = project.insert_scene_before_end(scene, 250.0, "Branch", "Scene").unwrap();
        let first_target = project.node(scene).unwrap().outputs[0].target;
        let second_target = project.node(inserted).unwrap().outputs[0].target;
        assert_eq!(first_target, Some(inserted));
        assert_eq!(second_target, Some(end));
    }
}
