use crate::graph::LoreCraftProject;
use std::time::{Duration, Instant};

type Snapshot = (LoreCraftProject, Option<u64>);
const HISTORY_LIMIT: usize = 61;
const TEXT_DEBOUNCE: Duration = Duration::from_millis(500);

#[derive(Default)]
pub struct HistoryState {
    snapshots: Vec<Snapshot>,
    cursor: usize,
    pending: Option<Snapshot>,
    pending_since: Option<Instant>,
    pointer_gesture: bool,
    scope_floor: Option<usize>,
}

impl HistoryState {
    pub fn new(project: &LoreCraftProject, active_id: Option<u64>) -> Self {
        let mut history = Self::default();
        history.reset(project, active_id);
        history
    }

    pub fn reset(&mut self, project: &LoreCraftProject, active_id: Option<u64>) {
        self.snapshots.clear();
        self.snapshots.push((project.clone(), active_id));
        self.cursor = 0;
        self.pending = None;
        self.pending_since = None;
        self.pointer_gesture = false;
        self.scope_floor = None;
    }

    /// Starts a scoped editing session (for example, drawing strokes) at the current snapshot.
    pub fn begin_scope(&mut self, project: &LoreCraftProject, active_id: Option<u64>) {
        self.record(project, active_id);
        self.scope_floor = Some(self.cursor);
    }

    pub fn end_scope(&mut self) {
        self.scope_floor = None;
    }

    pub fn can_undo(&self) -> bool {
        let above_floor = self.cursor > self.scope_floor.unwrap_or(0) || self.pending.is_some();
        !self.pointer_gesture && above_floor
    }

    pub fn can_redo(&self) -> bool {
        self.pending.is_none() && self.cursor + 1 < self.snapshots.len()
    }

    pub fn has_debounced_change(&self) -> bool {
        self.pending_since.is_some()
    }

    pub fn record(&mut self, project: &LoreCraftProject, active_id: Option<u64>) {
        let committed = &self.snapshots[self.cursor];
        if committed.0.same_edit_content(project) {
            self.snapshots[self.cursor].1 = active_id;
            self.pending = None;
            self.pending_since = None;
            self.pointer_gesture = false;
        } else {
            self.pending = Some((project.clone(), active_id));
            self.commit_pending();
        }
    }

    pub fn observe(&mut self, project: &LoreCraftProject, active_id: Option<u64>, pointer_down: bool, now: Instant) {
        let committed = &self.snapshots[self.cursor];
        let unchanged = if pointer_down || self.pointer_gesture {
            committed.0.same_edit_content(project) && committed.0.nodes == project.nodes
        } else {
            committed.0.same_edit_content(project)
        };
        if unchanged {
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

        let current = (project.clone(), active_id);
        if self.pointer_gesture {
            self.pending = Some(current);
            self.commit_pending();
        } else if !self.pending.as_ref().is_some_and(|pending| pending.0.same_edit_content(project) && pending.1 == active_id) {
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
            if let Some(floor) = self.scope_floor.as_mut() {
                *floor = floor.saturating_sub(1);
            }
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
    fn undo_redo_restores_characters_and_project_name() {
        use crate::characters::{Character, StateChange, StateOp};
        let mut project = LoreCraftProject::new_empty("Before");
        let before = project.clone();
        let mut history = HistoryState::new(&project, Some(1));
        project.characters.push(Character {
            id: 42,
            name: "Ada".into(),
            role: "Guide".into(),
            age: "30".into(),
            color: [1, 2, 3],
            vars: Vec::new(),
            icon: Some(vec![1]),
            icon_hidden: false,
        });
        project.nodes[0].state_changes.push(StateChange { character_id: 42, key: "mood".into(), op: StateOp::Set, value: "calm".into() });
        project.project_name = "After".into();
        history.record(&project, Some(1));
        let restored = history.undo().unwrap().0;
        assert!(restored == before);
        assert!(history.redo().unwrap().0 == project);
    }

    #[test]
    fn layout_after_delete_does_not_add_an_undo_step() {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes.iter().find(|node| node.kind == crate::graph::NodeKind::Scene).unwrap().id;
        let choice = project.add_typed_branch(parent, crate::graph::NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let before = project.nodes.clone();
        let mut history = HistoryState::new(&project, Some(choice));
        assert!(project.delete_node(choice));
        history.record(&project, Some(parent));
        for node in &mut project.nodes {
            node.pos[1] += 50.0;
        }
        let now = Instant::now();
        history.observe(&project, Some(parent), false, now);
        history.observe(&project, Some(parent), false, now + Duration::from_secs(1));
        assert_eq!(history.undo().unwrap().0.nodes, before);
        assert!(history.undo().is_none());
    }

    #[test]
    fn pointer_drag_is_one_history_step_on_release() {
        let project = LoreCraftProject::new_empty("test");
        let mut history = HistoryState::new(&project, Some(1));
        let start = Instant::now();
        let mut dragged = project.clone();
        dragged.nodes[0].pos[0] = 25.0;
        for millis in [0, 50, 100, 150] {
            history.observe(&dragged, Some(1), true, start + Duration::from_millis(millis));
            assert!(!history.can_undo());
        }
        history.observe(&dragged, Some(1), false, start + Duration::from_millis(151));
        assert!(history.can_undo());
        assert_eq!(history.undo().unwrap().0.nodes, project.nodes);
        assert_eq!(history.cursor, 0);
        assert!(history.can_redo());
    }

    #[test]
    fn record_snapshots_each_finished_stroke() {
        use crate::graph::{DrawingStroke, NodeKind};
        let mut project = LoreCraftProject::new_empty("test");
        let drawing = project.add_node(NodeKind::Drawing, "Sketch", [0.0, 0.0]);
        let mut history = HistoryState::new(&project, Some(drawing));
        let stroke = |x: f32| DrawingStroke { color: [30, 32, 36, 255], width: 4.0, points: vec![[0.0, 0.0], [x, x]] };

        project.node_mut(drawing).unwrap().drawing_strokes.push(stroke(10.0));
        history.record(&project, Some(drawing));
        project.node_mut(drawing).unwrap().drawing_strokes.push(stroke(20.0));
        history.record(&project, Some(drawing));

        let after_one = history.undo().unwrap().0;
        assert_eq!(after_one.node(drawing).unwrap().drawing_strokes.len(), 1);
        assert_eq!(after_one.node(drawing).unwrap().drawing_strokes[0].points[1], [10.0, 10.0]);
        let after_zero = history.undo().unwrap().0;
        assert!(after_zero.node(drawing).unwrap().drawing_strokes.is_empty());
        let after_redo = history.redo().unwrap().0;
        assert_eq!(after_redo.node(drawing).unwrap().drawing_strokes.len(), 1);
    }

    #[test]
    fn story_variable_edits_are_tracked_and_undo_restores_them() {
        use crate::graph::VariableKind;
        let mut project = LoreCraftProject::new_empty("test");
        let mut history = HistoryState::new(&project, Some(1));
        let id = project.add_variable("has_sword".into(), VariableKind::Bool, "true".into(), "Owns sword".into());
        assert_eq!(id, 1);
        history.record(&project, Some(1));
        assert!(history.can_undo());
        let restored = history.undo().expect("variable add should be undoable").0;
        assert!(restored.variables.is_empty());
        let mut redone = history.redo().expect("variable add should be redoable").0;
        assert_eq!(redone.variables.len(), 1);
        assert_eq!(redone.variables[0].kind, VariableKind::Bool);
        assert!(redone.delete_variable(id));
        assert!(redone.variables.is_empty());
    }

    #[test]
    fn text_edits_commit_after_debounce_and_redo() {
        let project = LoreCraftProject::new_empty("test");
        let mut history = HistoryState::new(&project, Some(1));
        let start = Instant::now();
        let mut edited = project.clone();
        edited.nodes[0].content = "draft".to_string();
        history.observe(&edited, Some(1), false, start);
        history.observe(&edited, Some(1), false, start + Duration::from_millis(499));
        assert_eq!(history.cursor, 0);
        history.observe(&edited, Some(1), false, start + Duration::from_millis(500));
        assert_eq!(history.cursor, 1);
        assert_eq!(history.undo().unwrap().0.nodes, project.nodes);
        assert_eq!(history.redo().unwrap().0.nodes, edited.nodes);
    }
}
