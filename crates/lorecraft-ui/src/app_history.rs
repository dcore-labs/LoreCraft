use crate::app::{LoreCraftApp, Screen};
use crate::canvas::CanvasState;
use crate::storage;
use std::time::{Duration, Instant};

impl LoreCraftApp {
    pub fn reset_history(&mut self) {
        self.history.reset(&self.project, self.active_id);
    }

    fn active_drawing_edit(&self) -> Option<u64> {
        self.editing_drawing_id.filter(|id| self.project.node(*id).is_some_and(|node| node.kind == crate::graph::NodeKind::Drawing))
    }

    fn history_status_label(&self, before: &crate::graph::LoreCraftProject, after: &crate::graph::LoreCraftProject, redo: bool) -> Option<String> {
        let label = |action: &str, title: &str| {
            let key = match (redo, action) {
                (false, "deleted") => "history.undo.deleted",
                (false, "created") => "history.undo.created",
                (false, _) => "history.undo.edited",
                (true, "deleted") => "history.redo.deleted",
                (true, "created") => "history.redo.created",
                (true, _) => "history.redo.edited",
            };
            Some(crate::i18n::t(self.lang, key).replace("{title}", title))
        };
        if let Some(node) = before.nodes.iter().find(|node| after.node(node.id).is_none()) {
            return label("deleted", &node.title);
        }
        if let Some(node) = after.nodes.iter().find(|node| before.node(node.id).is_none()) {
            return label("created", &node.title);
        }
        after.nodes.iter().find_map(|node| {
            let previous = before.node(node.id)?;
            let mut normalized = node.clone();
            normalized.pos = previous.pos;
            (previous != &normalized).then(|| label("edited", &node.title)).flatten()
        })
    }

    fn apply_history_snapshot(&mut self, snapshot: Option<(crate::graph::LoreCraftProject, Option<u64>)>, center_active: bool) {
        let Some((project, active_id)) = snapshot else {
            return;
        };
        let (pan, zoom) = (self.project.pan, self.project.zoom);
        let next_character_id = self.project.next_character_id.max(project.next_character_id);
        self.project = project;
        self.project.next_character_id = next_character_id;
        self.project.pan = pan;
        self.project.zoom = zoom;
        self.active_id = active_id;
        let heights = self.canvas.layout_heights(&self.project, self.reading_mode);
        crate::layout::auto_layout_with_heights(&mut self.project, &heights, self.reading_mode, crate::node_ui::layout_metrics());
        self.canvas.node_rects.clear();
        self.canvas.invalidate_layout();
        let editing_drawing =
            self.editing_drawing_id.is_some_and(|id| self.project.node(id).is_some_and(|node| node.kind == crate::graph::NodeKind::Drawing));
        if !editing_drawing {
            self.editing_drawing_id = None;
            self.history.end_scope();
            if center_active {
                self.canvas.pending_center_id = None;
                self.canvas.pending_smooth_center_id = active_id;
            }
        }
    }

    fn apply_drawing_strokes_snapshot(&mut self, drawing_id: u64, snapshot: Option<(crate::graph::LoreCraftProject, Option<u64>)>) {
        let Some((project, _)) = snapshot else {
            return;
        };
        let Some(strokes) = project.node(drawing_id).map(|node| node.drawing_strokes.clone()) else {
            return;
        };
        if let Some(node) = self.project.node_mut(drawing_id) {
            node.drawing_strokes = strokes;
        }
    }

    pub fn undo(&mut self) {
        if let Some(drawing_id) = self.active_drawing_edit() {
            let snapshot = self.history.undo();
            self.apply_drawing_strokes_snapshot(drawing_id, snapshot);
            return;
        }
        self.history.end_scope();
        let snapshot = self.history.undo();
        let label = snapshot.as_ref().and_then(|(after, _)| self.history_status_label(&self.project, after, false));
        self.apply_history_snapshot(snapshot, true);
        if let Some(label) = label {
            self.status_msg = label;
        }
    }

    pub fn redo(&mut self) {
        if let Some(drawing_id) = self.active_drawing_edit() {
            let snapshot = self.history.redo();
            self.apply_drawing_strokes_snapshot(drawing_id, snapshot);
            return;
        }
        self.history.end_scope();
        let snapshot = self.history.redo();
        let label = snapshot.as_ref().and_then(|(after, _)| self.history_status_label(&self.project, after, true));
        self.apply_history_snapshot(snapshot, true);
        if let Some(label) = label {
            self.status_msg = label;
        }
    }

    pub fn autosave_if_due(&mut self, now: Instant) {
        if self.show_recovery_prompt {
            return;
        }
        if now.duration_since(self.last_autosave) < Duration::from_secs(30) {
            return;
        }
        self.last_autosave = now;
        if self.has_open_project && self.is_dirty() {
            if let Err(error) = storage::write_autosave(&self.project, self.project_path.as_deref()) {
                self.status_msg = error;
            }
        }
    }

    pub fn recover_autosave(&mut self) {
        match storage::load_autosave() {
            Ok(project) => {
                let source_path = storage::load_autosave_source_path();
                self.apply_recovered_autosave(project, source_path);
            }
            Err(error) => self.status_msg = error,
        }
    }

    fn apply_recovered_autosave(&mut self, project: crate::graph::LoreCraftProject, source_path: Option<std::path::PathBuf>) {
        self.audio.stop();
        self.project = project;
        crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
        self.project_path = source_path;
        self.external_change_pending = false;
        self.suppress_external_prompt = false;
        self.file_stamp = self.project_path.as_deref().and_then(|path| {
            if !path.is_file() {
                return None;
            }
            let matches_draft = storage::load_project(path).map(|disk| self.project.same_content(&disk)).unwrap_or(false);
            matches_draft.then(|| storage::file_stamp(path).ok()).flatten()
        });
        self.canvas = CanvasState::default();
        self.canvas.prime_story_content(&self.project);
        self.activate_first_node();
        self.screen = Screen::Editor;
        self.has_open_project = true;
        self.focus_mode = false;
        self.playtest.open = false;
        self.saved_project = None;
        self.reset_history();
        self.show_recovery_prompt = false;
        self.recovery_info = None;
        self.last_autosave = Instant::now();
        self.status_msg = crate::i18n::t(self.lang, "autosave.restored").to_string();
    }

    pub fn discard_autosave(&mut self) {
        let source_path = storage::load_autosave_source_path();
        storage::remove_autosave(source_path.as_deref());
        self.show_recovery_prompt = false;
        self.recovery_info = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app_with_drawing() -> (LoreCraftApp, u64, u64) {
        let mut app = LoreCraftApp { has_open_project: true, ..Default::default() };
        let scene_id = app.project.nodes.iter().find(|node| node.kind == crate::graph::NodeKind::Scene).unwrap().id;
        let drawing_id = app.project.add_typed_branch(scene_id, crate::graph::NodeKind::Drawing, 300.0, "Branch", "Drawing").unwrap();
        app.active_id = Some(scene_id);
        app.reset_history();
        (app, scene_id, drawing_id)
    }

    fn add_stroke(app: &mut LoreCraftApp, drawing_id: u64, x: f32) {
        if let Some(node) = app.project.node_mut(drawing_id) {
            node.drawing_strokes.push(crate::graph::DrawingStroke { color: [0, 0, 0, 255], width: 2.0, points: vec![[0.0, 0.0], [x, x]] });
        }
        app.history.record(&app.project, app.active_id);
    }

    #[test]
    fn recovered_draft_conflicts_with_disk_file_before_first_save() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|value| value.as_nanos()).unwrap_or(0);
        let root = std::env::temp_dir().join(format!("lorecraft_recover_conflict_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("story.lorecraft");
        let mut disk = crate::graph::LoreCraftProject::new_empty("Disk version");
        disk.project_name = "Disk version".into();
        storage::save_project(&path, &disk).unwrap();
        let before = std::fs::read(&path).unwrap();

        let mut recovered = crate::graph::LoreCraftProject::new_empty("Recovered draft");
        recovered.project_name = "Recovered draft".into();
        let mut app = LoreCraftApp { show_recovery_prompt: true, ..Default::default() };
        app.apply_recovered_autosave(recovered, Some(path.clone()));
        assert_eq!(app.project_path.as_deref(), Some(path.as_path()));
        assert!(app.file_stamp.is_none());
        assert!(!app.external_change_pending);

        assert!(!app.save_current_project());
        assert!(app.external_change_pending);
        assert_eq!(std::fs::read(&path).unwrap(), before);

        let same = storage::load_project(&path).unwrap();
        let mut matching_app = LoreCraftApp { show_recovery_prompt: true, ..Default::default() };
        matching_app.apply_recovered_autosave(same, Some(path.clone()));
        assert_eq!(matching_app.file_stamp, storage::file_stamp(&path).ok());
        assert!(!matching_app.external_change_pending);
        assert!(matching_app.save_current_project());
        assert!(!matching_app.external_change_pending);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn undo_redo_during_drawing_edit_retains_camera_and_editing_state() {
        let (mut app, _scene_id, drawing_id) = app_with_drawing();
        app.start_drawing_edit(drawing_id);
        assert_eq!(app.editing_drawing_id, Some(drawing_id));

        add_stroke(&mut app, drawing_id, 10.0);
        let camera_before = app.canvas.scene_rect;

        app.undo();
        assert_eq!(app.editing_drawing_id, Some(drawing_id));
        assert!(app.canvas.pending_center_id.is_none());
        assert_eq!(app.canvas.scene_rect, camera_before);
        assert_eq!(app.active_id, Some(drawing_id));
        assert!(app.project.node(drawing_id).is_some_and(|node| node.drawing_strokes.is_empty()));

        app.redo();
        assert_eq!(app.editing_drawing_id, Some(drawing_id));
        assert!(app.canvas.pending_center_id.is_none());
        assert_eq!(app.canvas.scene_rect, camera_before);
        assert!(app.project.node(drawing_id).is_some_and(|node| node.drawing_strokes.len() == 1));
    }

    #[test]
    fn drawing_edit_undo_never_crosses_the_edit_start_snapshot() {
        let (mut app, scene_id, drawing_id) = app_with_drawing();
        if let Some(scene) = app.project.node_mut(scene_id) {
            scene.title = "Graph edit before drawing".into();
        }
        app.history.record(&app.project, app.active_id);
        let graph_title = app.project.node(scene_id).unwrap().title.clone();
        let camera_before = app.canvas.scene_rect;

        app.start_drawing_edit(drawing_id);
        add_stroke(&mut app, drawing_id, 10.0);

        app.undo();
        assert!(app.project.node(drawing_id).is_some_and(|node| node.drawing_strokes.is_empty()));
        app.undo();
        assert!(app.project.node(drawing_id).is_some_and(|node| node.drawing_strokes.is_empty()));
        assert_eq!(app.project.node(scene_id).unwrap().title, graph_title);
        assert_eq!(app.active_id, Some(drawing_id));
        assert_eq!(app.canvas.scene_rect, camera_before);

        app.redo();
        assert!(app.project.node(drawing_id).is_some_and(|node| node.drawing_strokes.len() == 1));
        assert_eq!(app.project.node(scene_id).unwrap().title, graph_title);
        assert_eq!(app.canvas.scene_rect, camera_before);
    }

    #[test]
    fn drawing_edit_undo_preserves_graph_edits_made_during_the_session() {
        let (mut app, scene_id, drawing_id) = app_with_drawing();
        app.start_drawing_edit(drawing_id);
        add_stroke(&mut app, drawing_id, 10.0);
        if let Some(scene) = app.project.node_mut(scene_id) {
            scene.title = "Graph edit during drawing".into();
        }
        app.history.record(&app.project, app.active_id);

        app.undo();
        assert_eq!(app.project.node(scene_id).unwrap().title, "Graph edit during drawing");
        assert_eq!(app.project.node(drawing_id).unwrap().drawing_strokes.len(), 1);
        app.undo();
        assert_eq!(app.project.node(scene_id).unwrap().title, "Graph edit during drawing");
        assert!(app.project.node(drawing_id).unwrap().drawing_strokes.is_empty());
        app.redo();
        assert_eq!(app.project.node(scene_id).unwrap().title, "Graph edit during drawing");
        assert_eq!(app.project.node(drawing_id).unwrap().drawing_strokes.len(), 1);
    }
}
