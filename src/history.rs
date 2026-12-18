use crate::graph::GraphNode;
use std::time::{Duration, Instant};

type Snapshot = (Vec<GraphNode>, Option<u64>, u64);
const HISTORY_LIMIT: usize = 61;
const TEXT_DEBOUNCE: Duration = Duration::from_millis(500);

fn same_nodes(left: &[GraphNode], right: &[GraphNode]) -> bool {
    left.len() == right.len()
        && left.iter().zip(right).all(|(left, right)| {
            if left.pos == right.pos {
                left == right
            } else {
                let mut node = right.clone();
                node.pos = left.pos;
                left == &node
            }
        })
}

#[derive(Default)]
pub struct HistoryState {
    snapshots: Vec<Snapshot>,
    cursor: usize,
    pending: Option<Snapshot>,
    pending_since: Option<Instant>,
    pointer_gesture: bool,
}

impl HistoryState {
    pub fn new(nodes: &[GraphNode], active_id: Option<u64>, next_id: u64) -> Self {
        let mut history = Self::default();
        history.reset(nodes, active_id, next_id);
        history
    }

    pub fn reset(&mut self, nodes: &[GraphNode], active_id: Option<u64>, next_id: u64) {
        self.snapshots.clear();
        self.snapshots.push((nodes.to_vec(), active_id, next_id));
        self.cursor = 0;
        self.pending = None;
        self.pending_since = None;
        self.pointer_gesture = false;
    }

    pub fn can_undo(&self) -> bool {
        !self.pointer_gesture && (self.cursor > 0 || self.pending.is_some())
    }

    pub fn can_redo(&self) -> bool {
        self.pending.is_none() && self.cursor + 1 < self.snapshots.len()
    }

    pub fn has_debounced_change(&self) -> bool {
        self.pending_since.is_some()
    }

    pub fn record(&mut self, nodes: &[GraphNode], active_id: Option<u64>, next_id: u64) {
        let committed = &self.snapshots[self.cursor];
        if same_nodes(&committed.0, nodes) && committed.2 == next_id {
            self.snapshots[self.cursor].1 = active_id;
            self.pending = None;
            self.pending_since = None;
            self.pointer_gesture = false;
        } else {
            self.pending = Some((nodes.to_vec(), active_id, next_id));
            self.commit_pending();
        }
    }

    pub fn observe(&mut self, nodes: &[GraphNode], active_id: Option<u64>, next_id: u64, pointer_down: bool, now: Instant) {
        let committed = &self.snapshots[self.cursor];
        let unchanged = if pointer_down || self.pointer_gesture { committed.0 == nodes } else { same_nodes(&committed.0, nodes) };
        if unchanged && committed.2 == next_id {
            self.snapshots[self.cursor].1 = active_id;
            self.pending = None;
            self.pending_since = None;
            self.pointer_gesture = false;
            return;
        }

        if pointer_down {
            self.pointer_gesture = true;
            self.pending = None;
            self.pending_since = None;
            return;
        }

        let current = (nodes.to_vec(), active_id, next_id);
        if self.pointer_gesture {
            self.pending = Some(current);
            self.commit_pending();
        } else if !self.pending.as_ref().is_some_and(|pending| same_nodes(&pending.0, nodes) && pending.1 == active_id && pending.2 == next_id) {
            self.pending = Some(current);
            self.pending_since = Some(now);
        } else if self.pending_since.is_some_and(|since| now.duration_since(since) >= TEXT_DEBOUNCE) {
            self.commit_pending();
        }
    }

    pub fn undo(&mut self) -> Option<Snapshot> {
        self.commit_pending();
        if !self.can_undo() {
            return None;
        }
        self.cursor -= 1;
        self.snapshots.get(self.cursor).cloned()
    }

    pub fn redo(&mut self) -> Option<Snapshot> {
        self.commit_pending();
        if !self.can_redo() {
            return None;
        }
        self.cursor += 1;
        self.snapshots.get(self.cursor).cloned()
    }

    fn commit_pending(&mut self) {
        let Some(snapshot) = self.pending.take() else {
            return;
        };
        self.snapshots.truncate(self.cursor + 1);
        self.snapshots.push(snapshot);
        if self.snapshots.len() > HISTORY_LIMIT {
            self.snapshots.remove(0);
        } else {
            self.cursor += 1;
        }
        self.cursor = self.snapshots.len() - 1;
        self.pending_since = None;
        self.pointer_gesture = false;
    }
}

#[cfg(test)]
mod tests {
    use super::HistoryState;
    use crate::graph::LoreCraftProject;
    use std::time::{Duration, Instant};

    #[test]
    fn layout_after_delete_does_not_add_an_undo_step() {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes.iter().find(|node| node.kind == crate::graph::NodeKind::Scene).unwrap().id;
        let choice = project.add_typed_branch(parent, crate::graph::NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let before = project.nodes.clone();
        let mut history = HistoryState::new(&project.nodes, Some(choice), project.next_id);
        assert!(project.delete_node(choice));
        history.record(&project.nodes, Some(parent), project.next_id);
        for node in &mut project.nodes {
            node.pos[1] += 50.0;
        }
        let now = Instant::now();
        history.observe(&project.nodes, Some(parent), project.next_id, false, now);
        history.observe(&project.nodes, Some(parent), project.next_id, false, now + Duration::from_secs(1));
        assert_eq!(history.undo().unwrap().0, before);
        assert!(history.undo().is_none());
    }

    #[test]
    fn pointer_drag_is_one_history_step_on_release() {
        let project = LoreCraftProject::new_empty("test");
        let mut history = HistoryState::new(&project.nodes, Some(1), project.next_id);
        let start = Instant::now();
        let mut dragged = project.nodes.clone();
        dragged[0].pos[0] = 25.0;
        for millis in [0, 50, 100, 150] {
            history.observe(&dragged, Some(1), project.next_id, true, start + Duration::from_millis(millis));
            assert!(!history.can_undo());
        }
        history.observe(&dragged, Some(1), project.next_id, false, start + Duration::from_millis(151));
        assert!(history.can_undo());
        assert_eq!(history.undo().unwrap().0, project.nodes);
        assert_eq!(history.cursor, 0);
        assert!(history.can_redo());
    }

    #[test]
    fn text_edits_commit_after_debounce_and_redo() {
        let project = LoreCraftProject::new_empty("test");
        let mut history = HistoryState::new(&project.nodes, Some(1), project.next_id);
        let start = Instant::now();
        let mut edited = project.nodes.clone();
        edited[0].content = "draft".to_string();
        history.observe(&edited, Some(1), 2, false, start);
        history.observe(&edited, Some(1), 2, false, start + Duration::from_millis(499));
        assert_eq!(history.cursor, 0);
        history.observe(&edited, Some(1), 2, false, start + Duration::from_millis(500));
        assert_eq!(history.cursor, 1);
        assert_eq!(history.undo().unwrap().0, project.nodes);
        assert_eq!(history.redo().unwrap().0, edited);
    }
}
