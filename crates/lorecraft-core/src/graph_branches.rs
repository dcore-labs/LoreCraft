use crate::graph::{Diagnostic, DiagnosticKind, GraphNode, LoreCraftProject, NodeKind, OutputPort};
use std::collections::{HashSet, VecDeque};

impl LoreCraftProject {
    pub fn flow_sequence(&self, node_id: u64) -> Vec<u64> {
        if self.node(node_id).is_none() {
            return Vec::new();
        }
        // The Flow view always renders the whole document in reading order,
        // starting at the title page whenever the project has one.
        let title_id = self.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).map(|node| node.id);
        let start_node = title_id.unwrap_or_else(|| {
            let mut highest_spine = None;
            let mut visited = HashSet::new();
            let mut current = node_id;
            loop {
                if !visited.insert(current) {
                    break;
                }
                let Some(node) = self.node(current) else {
                    break;
                };
                if node.kind.is_spine() {
                    highest_spine = Some(current);
                }
                match self.parent_of(current) {
                    Some(parent) => current = parent,
                    None => break,
                }
            }
            highest_spine.unwrap_or(node_id)
        });

        let mut result = Vec::new();
        let mut visited = HashSet::new();
        let mut pending = vec![start_node];
        while let Some(current) = pending.pop() {
            if !visited.insert(current) {
                continue;
            }
            let Some(node) = self.node(current) else {
                continue;
            };
            if !node.kind.is_attached() {
                result.push(current);
            }
            let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
            if node.kind == NodeKind::TitlePage {
                // Multiple chapters/scenes under the title page act as parallel story spines.
                for child in children.iter().rev().copied() {
                    if self.node(child).is_some_and(|child| child.kind.is_spine()) {
                        pending.push(child);
                    }
                }
            } else if node.kind == NodeKind::Choice {
                // Only the chosen branch belongs to the reading flow.
                if let Some(next) = self.spine_child(node, &children) {
                    pending.push(next);
                }
            } else {
                // Keep side plot nodes (Quest, Todo, Lore, ...) in document order
                // while skipping attached annotations such as Comments and Materials.
                for child in children.iter().rev().copied() {
                    if self.node(child).is_some_and(|child| !child.kind.is_attached()) {
                        pending.push(child);
                    }
                }
            }
        }
        result
    }

    pub fn spine_child(&self, node: &GraphNode, children: &[u64]) -> Option<u64> {
        let find = |predicate: &dyn Fn(&GraphNode) -> bool| children.iter().copied().find(|id| self.node(*id).is_some_and(predicate));
        if node.kind == NodeKind::Choice {
            node.primary_option_id
                .filter(|id| children.contains(id) && self.node(*id).is_some_and(|child| child.kind == NodeKind::Option))
                .or_else(|| find(&|child| child.kind == NodeKind::Option && child.option_mode == crate::graph::OptionMode::Merge))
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
                    let shared = self.nodes.iter().any(|other| {
                        other.id != id && (other.redirect_target == Some(child.id) || other.outputs.iter().any(|port| port.target == Some(child.id)))
                    });
                    if !shared {
                        removed.insert(child.id);
                    }
                    continuations.extend(
                        child
                            .outputs
                            .iter()
                            .filter_map(|port| port.target)
                            .chain(child.redirect_target)
                            .filter(|target| self.node(*target).is_some_and(|next| next.kind != NodeKind::Option)),
                    );
                } else {
                    continuations.push(child.id);
                }
            }
        } else {
            continuations.extend(node.outputs.iter().filter_map(|port| port.target).chain(node.redirect_target));
        }
        continuations.retain(|target| !removed.contains(target) && self.node(*target).is_some());
        let mut seen = std::collections::HashSet::new();
        continuations.retain(|target| seen.insert(*target));
        continuations.sort_by_key(|target| !self.node(*target).is_some_and(|node| node.kind.is_spine()));
        let title_children: std::collections::HashSet<u64> = self
            .nodes
            .iter()
            .filter(|node| node.kind == NodeKind::TitlePage)
            .flat_map(|node| node.outputs.iter().filter_map(|port| port.target))
            .collect();
        self.nodes.retain(|node| !removed.contains(&node.id));
        let mut next_id = self.next_id;
        for parent in &mut self.nodes {
            let existing_targets: std::collections::HashSet<u64> =
                parent.outputs.iter().filter_map(|port| port.target).filter(|target| !removed.contains(target)).collect();
            let replacements: Vec<u64> = continuations
                .iter()
                .copied()
                .filter(|target| *target != parent.id)
                .filter(|target| parent.kind == NodeKind::TitlePage || !title_children.contains(target))
                .filter(|target| !existing_targets.contains(target))
                .collect();
            if parent.kind == NodeKind::Choice && parent.primary_option_id.is_some_and(|target| removed.contains(&target)) {
                parent.primary_option_id = None;
            }
            if parent.redirect_target.is_some_and(|target| removed.contains(&target)) {
                parent.redirect_target = replacements.first().copied();
            }
            let mut outputs = Vec::new();
            for port in parent.outputs.drain(..) {
                if !port.target.is_some_and(|target| removed.contains(&target)) {
                    outputs.push(port);
                    continue;
                }
                // A Choice must retain only its remaining options when an Option is deleted.
                if kind == NodeKind::Option && parent.kind == NodeKind::Choice {
                    continue;
                }
                for (index, target) in replacements.iter().copied().enumerate() {
                    let mut replacement = port.clone();
                    if index > 0 {
                        replacement.id = next_id;
                        next_id += 1;
                        replacement.label.clear();
                    }
                    replacement.target = Some(target);
                    outputs.push(replacement);
                }
            }
            parent.outputs = outputs;
        }
        self.next_id = next_id;
        true
    }

    /// Returns downstream non-terminal nodes that would have no remaining incoming
    /// edges if `id` were deleted, in ascending node ID order.
    pub fn orphaned_nodes_after_delete(&self, id: u64) -> Vec<u64> {
        let Some(node) = self.node(id) else {
            return Vec::new();
        };
        let mut downstream = HashSet::new();
        let mut pending: VecDeque<u64> = node.outputs.iter().filter_map(|port| port.target).chain(node.redirect_target).collect();
        while let Some(target) = pending.pop_front() {
            if target == id || !downstream.insert(target) {
                continue;
            }
            if let Some(target_node) = self.node(target) {
                pending.extend(target_node.outputs.iter().filter_map(|port| port.target).chain(target_node.redirect_target));
            }
        }
        if downstream.is_empty() {
            return Vec::new();
        }
        let mut after = self.clone();
        if !after.delete_node(id) {
            return Vec::new();
        }
        let incoming: HashSet<u64> =
            after.nodes.iter().flat_map(|node| node.outputs.iter().filter_map(|port| port.target).chain(node.redirect_target)).collect();
        let mut orphans: Vec<u64> = after
            .nodes
            .iter()
            .filter(|node| downstream.contains(&node.id))
            .filter(|node| !matches!(node.kind, NodeKind::End | NodeKind::TitlePage))
            .filter(|node| !incoming.contains(&node.id))
            .map(|node| node.id)
            .collect();
        orphans.sort_unstable();
        orphans
    }

    /// Reports diagnostics for downstream nodes that would become orphaned by deleting `id`.
    pub fn deletion_diagnostics(&self, id: u64) -> Vec<Diagnostic> {
        self.orphaned_nodes_after_delete(id)
            .into_iter()
            .map(|node_id| Diagnostic { kind: DiagnosticKind::OrphanedNode, node_id: Some(node_id), related_id: Some(id) })
            .collect()
    }

    /// Returns the first parent node that has an output targeting `id`.
    pub fn parent_of(&self, id: u64) -> Option<u64> {
        self.nodes.iter().find_map(|parent| (parent.id != id && parent.outputs.iter().any(|port| port.target == Some(id))).then_some(parent.id))
    }

    /// World-space anchor for a drawing node: its parent's top-left corner, or its own as fallback.
    pub fn drawing_anchor_pos(&self, drawing_id: u64) -> Option<[f32; 2]> {
        let drawing = self.node(drawing_id)?;
        Some(self.parent_of(drawing_id).and_then(|id| self.node(id)).map(|parent| parent.pos).unwrap_or(drawing.pos))
    }

    fn sibling_swap_indices(&self, id: u64, delta: isize) -> Option<(usize, usize, usize)> {
        let (parent_index, parent) =
            self.nodes.iter().enumerate().find(|(_, parent)| parent.id != id && parent.outputs.iter().any(|port| port.target == Some(id)))?;
        let connected: Vec<usize> = parent.outputs.iter().enumerate().filter(|(_, port)| port.target.is_some()).map(|(index, _)| index).collect();
        let position = connected.iter().position(|&index| parent.outputs[index].target == Some(id))?;
        let target_position = position.checked_add_signed(delta)?;
        let &swap_index = connected.get(target_position)?;
        if parent.outputs[swap_index].target == Some(id) {
            return None;
        }
        Some((parent_index, connected[position], swap_index))
    }

    pub fn can_move_node_up(&self, id: u64) -> bool {
        self.sibling_swap_indices(id, -1).is_some()
    }

    pub fn can_move_node_down(&self, id: u64) -> bool {
        self.sibling_swap_indices(id, 1).is_some()
    }

    /// Moves `id` one connected sibling earlier in its parent's output order.
    pub fn move_node_up(&mut self, id: u64) -> bool {
        self.move_node_by(id, -1)
    }

    /// Moves `id` one connected sibling later in its parent's output order.
    pub fn move_node_down(&mut self, id: u64) -> bool {
        self.move_node_by(id, 1)
    }

    fn move_node_by(&mut self, id: u64, delta: isize) -> bool {
        let Some((parent_index, from, to)) = self.sibling_swap_indices(id, delta) else {
            return false;
        };
        self.nodes[parent_index].outputs.swap(from, to);
        true
    }

    /// Shared parent/child rules for adding a child node of `kind` under `parent_id`.
    pub fn check_child_kind(&self, parent_id: u64, kind: NodeKind) -> Result<(), String> {
        let parent = self.node(parent_id).ok_or_else(|| format!("Parent node not found: {parent_id}"))?;
        if parent.kind.is_terminal() {
            return Err(format!("Cannot add {} child under terminal {} node", kind.english_name(), parent.kind.english_name()));
        }
        if parent.kind == NodeKind::TitlePage
            && !matches!(kind, NodeKind::Scene | NodeKind::Chapter | NodeKind::Comment | NodeKind::Material | NodeKind::Drawing)
        {
            return Err(format!("Cannot add {} child directly under Title Page", kind.english_name()));
        }
        if kind == NodeKind::Option && parent.kind != NodeKind::Choice {
            return Err(format!("Option nodes must be added under Choice, not under {}", parent.kind.english_name()));
        }
        Ok(())
    }

    pub fn add_typed_branch(&mut self, src: u64, kind: NodeKind, below: f32, branch_word: &str, title_word: &str) -> Option<u64> {
        self.add_typed_branch_with_option_title(src, kind, below, branch_word, title_word, "Option")
    }

    pub fn add_typed_branch_with_option_title(
        &mut self,
        src: u64,
        kind: NodeKind,
        below: f32,
        branch_word: &str,
        title_word: &str,
        option_title: &str,
    ) -> Option<u64> {
        self.check_child_kind(src, kind).ok()?;
        let pos = self.nodes.iter().find(|n| n.id == src)?.pos;
        let title = self.next_node_title(title_word);
        let new_id = self.alloc_id();
        let port_id = self.alloc_id();
        let offset_x = self.nodes.iter().find(|n| n.id == src).map(|n| n.outputs.len() as f32 * 300.0).unwrap_or(0.0);
        if let Some(source) = self.nodes.iter_mut().find(|n| n.id == src) {
            let num = source.outputs.len() + 1;
            source.outputs.push(OutputPort { id: port_id, label: format!("{} {}", branch_word, num), target: Some(new_id) });
        }
        let mut node = GraphNode::new(new_id, kind, title);
        node.pos = [pos[0] + offset_x, pos[1] + below];
        self.nodes.push(node);
        if kind == NodeKind::Choice {
            for _ in 1..=2 {
                self.add_typed_branch_with_option_title(new_id, NodeKind::Option, 180.0, branch_word, option_title, option_title)?;
            }
        }
        Some(new_id)
    }

    pub fn add_option_to_choice(&mut self, choice_id: u64, below: f32, branch_word: &str, title_word: &str) -> Option<u64> {
        if self.node(choice_id)?.kind != NodeKind::Choice {
            return None;
        }
        self.add_typed_branch(choice_id, NodeKind::Option, below, branch_word, title_word)
    }

    #[allow(dead_code)]
    pub fn insert_scene_before_end(&mut self, src: u64, below: f32, branch_word: &str, scene_word: &str) -> Option<u64> {
        let source = self.node(src)?;
        if !source.kind.is_spine() || source.kind.is_terminal() {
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
        let mut node = GraphNode::new(id, NodeKind::Scene, self.next_node_title(scene_word));
        node.pos = [pos[0], pos[1] + below];
        node.outputs.push(OutputPort { id: next_port, label: format!("{} 1", branch_word), target: Some(end_id) });
        self.nodes.push(node);
        Some(id)
    }

    pub fn insert_node_between(&mut self, src: u64, next_id: u64, kind: NodeKind, below: f32, branch_word: &str, title_word: &str) -> Option<u64> {
        if !matches!(kind, NodeKind::Scene | NodeKind::State | NodeKind::Chapter | NodeKind::Choice | NodeKind::Dialogue | NodeKind::Jump) {
            return None;
        }
        let source = self.node(src)?;
        if !(source.kind.is_spine() && !source.kind.is_terminal()
            || source.kind == NodeKind::Option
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
        self.node_mut(src)?.outputs.iter_mut().find(|p| p.id == port_id)?.target = Some(id);
        let mut node = GraphNode::new(id, kind, title);
        node.pos = [pos[0], pos[1] + below];
        if kind == NodeKind::Jump {
            node.redirect_target = Some(next_id);
        } else {
            let port = self.alloc_id();
            node.outputs.push(OutputPort { id: port, label: format!("{} 1", branch_word), target: Some(next_id) });
        }
        self.nodes.push(node);
        Some(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_choice_inline_preserves_continuation() {
        let mut project = LoreCraftProject::new_empty("Story");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap();
        let next = project.add_typed_branch(parent, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let choice = project.insert_node_between(parent, next, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        assert_eq!(project.node(choice).unwrap().kind, NodeKind::Choice);
        assert_eq!(project.node(parent).unwrap().outputs[0].target, Some(choice));
        assert_eq!(project.node(choice).unwrap().outputs[0].target, Some(next));
    }

    #[test]
    fn insert_jump_on_option_preserves_continuation_without_output() {
        let mut project = LoreCraftProject::new_empty("Story");
        let option = project.add_node(NodeKind::Option, "Option", [0.0, 0.0]);
        let scene = project.add_typed_branch(option, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let jump = project.insert_node_between(option, scene, NodeKind::Jump, 300.0, "Branch", "Jump").unwrap();
        assert_eq!(project.node(option).unwrap().outputs[0].target, Some(jump));
        assert_eq!(project.node(jump).unwrap().redirect_target, Some(scene));
        assert!(project.node(jump).unwrap().outputs.is_empty());
    }

    fn choice_project() -> (LoreCraftProject, u64, u64, Vec<u64>) {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap();
        let choice = project.add_typed_branch(parent, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let options = project.node(choice).unwrap().outputs.iter().filter_map(|port| port.target).collect();
        (project, parent, choice, options)
    }

    fn connect(project: &mut LoreCraftProject, from: u64, to: u64) {
        let id = project.alloc_id();
        project.node_mut(from).unwrap().outputs.push(OutputPort { id, label: String::new(), target: Some(to) });
    }

    #[test]
    fn deleting_cycle_node_does_not_create_self_link() {
        let mut project = LoreCraftProject::new_empty("test");
        let a = project.nodes[1].id;
        let b = project.add_node(NodeKind::Scene, "B", [0.0, 0.0]);
        connect(&mut project, a, b);
        connect(&mut project, b, a);
        assert!(project.delete_node(b));
        assert!(project.node(a).unwrap().outputs.iter().all(|port| port.target != Some(a) && port.target.is_some()));
    }

    #[test]
    fn deleting_choice_keeps_shared_option() {
        let (mut project, parent, choice, options) = choice_project();
        let other = project.add_typed_branch(parent, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        connect(&mut project, other, options[0]);
        assert!(project.delete_node(choice));
        assert!(project.node(options[0]).is_some());
        assert!(project.node(options[1]).is_none());
        assert!(project.node(other).unwrap().outputs.iter().any(|port| port.target == Some(options[0])));
    }

    #[test]
    fn deleting_spine_preserves_side_children() {
        let mut project = LoreCraftProject::new_empty("test");
        let title = project.nodes[0].id;
        let scene = project.nodes[1].id;
        let next = project.add_typed_branch(scene, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let quest = project.add_typed_branch(scene, NodeKind::Quest, 300.0, "Branch", "Quest").unwrap();
        assert!(project.delete_node(scene));
        let outputs = &project.node(title).unwrap().outputs;
        assert!(outputs.iter().any(|port| port.target == Some(next)));
        assert!(outputs.iter().any(|port| port.target == Some(quest)));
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
        let mut history = crate::history::HistoryState::new(&project, Some(choice));
        assert!(project.delete_node(choice));
        assert!(project.node(choice).is_none());
        assert!(options.iter().all(|id| project.node(*id).is_none()));
        for id in &downstream {
            assert!(project.node(*id).is_some());
            assert!(project.node(parent).unwrap().outputs.iter().any(|port| port.target == Some(*id)));
        }
        let after = project.nodes.clone();
        history.record(&project, Some(parent));
        assert_eq!(history.undo().unwrap().0.nodes, before);
        assert!(history.undo().is_none());
        assert_eq!(history.redo().unwrap().0.nodes, after);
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
    fn adding_option_to_choice_allows_more_than_two_options() {
        let (mut project, _, choice, options) = choice_project();
        assert_eq!(options.len(), 2);
        let third = project.add_option_to_choice(choice, 180.0, "Branch", "Option").unwrap();
        let fourth = project.add_option_to_choice(choice, 180.0, "Branch", "Option").unwrap();
        let option_ids: Vec<u64> = project
            .node(choice)
            .unwrap()
            .outputs
            .iter()
            .filter_map(|port| port.target)
            .filter(|id| project.node(*id).is_some_and(|node| node.kind == NodeKind::Option))
            .collect();
        assert_eq!(option_ids.len(), 4);
        assert!(option_ids.contains(&third) && option_ids.contains(&fourth));
        assert_eq!(project.node(third).unwrap().title, "Option 3");
        assert_eq!(project.node(fourth).unwrap().title, "Option 4");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        assert!(project.add_option_to_choice(scene, 180.0, "Branch", "Option").is_none());
        assert!(project.validate().is_empty());
    }

    #[test]
    fn localized_option_prefix_is_used_for_auto_spawned_and_added_options() {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap();
        let choice = project.add_typed_branch_with_option_title(parent, NodeKind::Choice, 300.0, "Ветка", "Выбор", "Вариант").unwrap();
        let options: Vec<u64> = project
            .node(choice)
            .unwrap()
            .outputs
            .iter()
            .filter_map(|port| port.target)
            .filter(|id| project.node(*id).is_some_and(|node| node.kind == NodeKind::Option))
            .collect();
        assert_eq!(options.len(), 2);
        assert_eq!(project.node(options[0]).unwrap().title, "Вариант 1");
        assert_eq!(project.node(options[1]).unwrap().title, "Вариант 2");
        let third = project.add_option_to_choice(choice, 180.0, "Ветка", "Вариант").unwrap();
        assert_eq!(project.node(third).unwrap().title, "Вариант 3");
        assert!(project.validate().is_empty());
    }

    #[test]
    fn deleting_scene_under_chapter_keeps_sibling_chapters_parallel() {
        let mut project = LoreCraftProject::new_empty("Acts");
        let title = project.nodes[0].id;
        project.nodes.truncate(1);
        project.nodes[0].outputs.clear();
        let chapter_one = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Act I").unwrap();
        let chapter_two = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Act II").unwrap();
        let chapter_three = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Act III").unwrap();
        let scene_one = project.add_typed_branch(chapter_one, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let _scene_two = project.add_typed_branch(chapter_two, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let _scene_three = project.add_typed_branch(chapter_three, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        connect(&mut project, scene_one, chapter_two);
        assert!(project.delete_node(scene_one));
        let title_outputs = &project.node(title).unwrap().outputs;
        assert_eq!(title_outputs.iter().filter(|port| port.target == Some(chapter_two)).count(), 1);
        assert!(project.node(chapter_one).unwrap().outputs.iter().all(|port| port.target != Some(chapter_two)));
        crate::layout::auto_layout(&mut project, false, crate::layout::LayoutMetrics { wing_width: 176.0, wing_gap: 8.0 });
        let positions: Vec<_> = [chapter_one, chapter_two, chapter_three].into_iter().map(|id| project.node(id).unwrap().pos).collect();
        assert!(positions.iter().all(|pos| pos[1] == positions[0][1]));
        assert!(positions[0][0] < positions[1][0] && positions[1][0] < positions[2][0]);
        assert!(project.validate().is_empty());
    }

    #[test]
    fn deleting_option_flags_only_downstream_nodes_left_without_incoming_edges() {
        let (mut single_project, _, _choice, single_options) = choice_project();
        let orphan_scene = single_project.add_typed_branch(single_options[0], NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        assert_eq!(single_project.orphaned_nodes_after_delete(single_options[0]), vec![orphan_scene]);
        let diagnostics = single_project.deletion_diagnostics(single_options[0]);
        assert!(diagnostics.iter().any(|diagnostic| diagnostic.kind == DiagnosticKind::OrphanedNode
            && diagnostic.node_id == Some(orphan_scene)
            && diagnostic.related_id == Some(single_options[0])));

        let (mut converging_project, _, _choice, converging_options) = choice_project();
        let shared_scene = converging_project.add_typed_branch(converging_options[0], NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        connect(&mut converging_project, converging_options[1], shared_scene);
        assert!(converging_project.orphaned_nodes_after_delete(converging_options[0]).is_empty());
        assert!(converging_project.deletion_diagnostics(converging_options[0]).is_empty());
    }

    #[test]
    fn moving_sibling_nodes_respects_output_order_and_boundaries() {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let first = project.add_typed_branch(parent, NodeKind::Quest, 300.0, "Branch", "Quest").unwrap();
        let second = project.add_typed_branch(parent, NodeKind::Todo, 300.0, "Branch", "TODO").unwrap();
        assert_eq!(project.parent_of(first), Some(parent));
        assert!(!project.can_move_node_up(first));
        assert!(project.can_move_node_up(second));
        assert!(project.can_move_node_down(first));
        assert!(!project.can_move_node_down(second));
        assert!(project.move_node_up(second));
        let targets: Vec<u64> = project
            .node(parent)
            .unwrap()
            .outputs
            .iter()
            .filter_map(|port| port.target)
            .filter(|target| *target == first || *target == second)
            .collect();
        assert_eq!(targets, vec![second, first]);
        assert!(!project.move_node_up(second));
        assert!(project.move_node_down(second));
        assert!(!project.move_node_down(second));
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

    #[test]
    fn flow_sequence_from_scene_inside_chapter() {
        let mut project = LoreCraftProject::new_empty("test");
        let title = project.nodes[0].id;
        let initial_scene = project.nodes[1].id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter").unwrap();
        let scene = project.add_typed_branch(chapter, NodeKind::Scene, 300.0, "Branch", "Scene 1").unwrap();
        let next = project.add_typed_branch(scene, NodeKind::Scene, 300.0, "Branch", "Scene 2").unwrap();
        let result = project.flow_sequence(scene);
        assert_eq!(result, vec![title, initial_scene, chapter, scene, next]);
    }

    #[test]
    fn flow_sequence_lists_multi_chapter_story_in_order() {
        let mut project = LoreCraftProject::new_empty("Multi");
        let title = project.nodes[0].id;
        project.nodes.truncate(1);
        project.nodes[0].outputs.clear();
        let chapter_one = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter 1").unwrap();
        let scene_one = project.add_typed_branch(chapter_one, NodeKind::Scene, 300.0, "Branch", "Scene 1").unwrap();
        let chapter_two = project.add_typed_branch(scene_one, NodeKind::Chapter, 300.0, "Branch", "Chapter 2").unwrap();
        let scene_two = project.add_typed_branch(chapter_two, NodeKind::Scene, 300.0, "Branch", "Scene 2").unwrap();
        let result = project.flow_sequence(scene_two);
        assert_eq!(result, vec![title, chapter_one, scene_one, chapter_two, scene_two]);
    }

    #[test]
    fn flow_sequence_respects_primary_option_id() {
        let mut project = LoreCraftProject::new_empty("test");
        let title = project.nodes[0].id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter").unwrap();
        let choice = project.add_typed_branch(chapter, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let options: Vec<u64> = project.node(choice).unwrap().outputs.iter().filter_map(|port| port.target).collect();
        assert_eq!(options.len(), 2);
        let primary = options[1];
        let secondary = options[0];
        project.node_mut(choice).unwrap().primary_option_id = Some(primary);
        let primary_scene = project.add_typed_branch(primary, NodeKind::Scene, 300.0, "Branch", "PrimaryScene").unwrap();
        let secondary_scene = project.add_typed_branch(secondary, NodeKind::Scene, 300.0, "Branch", "SecondaryScene").unwrap();
        let result = project.flow_sequence(choice);
        assert!(result.contains(&primary_scene));
        assert!(!result.contains(&secondary_scene));
    }

    #[test]
    fn flow_sequence_excludes_attached_nodes() {
        let mut project = LoreCraftProject::new_empty("test");
        let title = project.nodes[0].id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter").unwrap();
        let scene = project.add_typed_branch(chapter, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let comment = project.add_node(NodeKind::Comment, "Comment", [0.0, 0.0]);
        let _port_id = project.alloc_id();
        project.node_mut(comment).unwrap().outputs.push(OutputPort { id: _port_id, label: String::new(), target: Some(scene) });
        let material = project.add_node(NodeKind::Material, "Material", [0.0, 0.0]);
        let _port_id = project.alloc_id();
        project.node_mut(material).unwrap().outputs.push(OutputPort { id: _port_id, label: String::new(), target: Some(scene) });
        let drawing = project.add_node(NodeKind::Drawing, "Drawing", [0.0, 0.0]);
        let _port_id = project.alloc_id();
        project.node_mut(drawing).unwrap().outputs.push(OutputPort { id: _port_id, label: String::new(), target: Some(scene) });
        let result = project.flow_sequence(scene);
        assert!(result.contains(&chapter));
        assert!(result.contains(&scene));
        assert!(!result.contains(&comment));
        assert!(!result.contains(&material));
        assert!(!result.contains(&drawing));
    }

    #[test]
    fn flow_sequence_terminates_on_cycle() {
        let mut project = LoreCraftProject::new_empty("test");
        let title = project.nodes[0].id;
        let initial_scene = project.nodes[1].id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter").unwrap();
        let scene1 = project.add_typed_branch(chapter, NodeKind::Scene, 300.0, "Branch", "Scene1").unwrap();
        let scene2 = project.add_typed_branch(scene1, NodeKind::Scene, 300.0, "Branch", "Scene2").unwrap();
        let _port_id = project.alloc_id();
        project.node_mut(scene2).unwrap().outputs.push(OutputPort { id: _port_id, label: String::new(), target: Some(scene1) });
        let result = project.flow_sequence(scene1);
        assert_eq!(result, vec![title, initial_scene, chapter, scene1, scene2]);
    }

    #[test]
    fn flow_sequence_from_nonexistent_node() {
        let project = LoreCraftProject::new_empty("test");
        let result = project.flow_sequence(999);
        assert!(result.is_empty());
    }

    #[test]
    fn flow_sequence_from_chapter_itself() {
        let mut project = LoreCraftProject::new_empty("test");
        let title = project.nodes[0].id;
        let initial_scene = project.nodes[1].id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter").unwrap();
        let result = project.flow_sequence(chapter);
        assert_eq!(result, vec![title, initial_scene, chapter]);
    }
}
