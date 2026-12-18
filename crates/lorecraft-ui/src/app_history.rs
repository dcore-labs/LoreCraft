use crate::app::{LoreCraftApp, Screen};
use crate::canvas::CanvasState;
use crate::storage;
use std::time::{Duration, Instant};

impl LoreCraftApp {
    pub fn reset_history(&mut self) {
        self.history.reset(&self.project, self.active_id);
    }

    pub fn undo(&mut self) {
        if let Some((project, active_id)) = self.history.undo() {
            let (pan, zoom) = (self.project.pan, self.project.zoom);
            let next_character_id = self.project.next_character_id.max(project.next_character_id);
            self.project = project;
            self.project.next_character_id = next_character_id;
            self.project.pan = pan;
            self.project.zoom = zoom;
            self.active_id = active_id;
            crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
            self.canvas.node_rects.clear();
            self.canvas.pending_center_id = active_id;
        }
    }

    pub fn redo(&mut self) {
        if let Some((project, active_id)) = self.history.redo() {
            let (pan, zoom) = (self.project.pan, self.project.zoom);
            let next_character_id = self.project.next_character_id.max(project.next_character_id);
            self.project = project;
            self.project.next_character_id = next_character_id;
            self.project.pan = pan;
            self.project.zoom = zoom;
            self.active_id = active_id;
            crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
            self.canvas.node_rects.clear();
            self.canvas.pending_center_id = active_id;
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
                self.project = project;
                crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
                self.project_path = storage::load_autosave_source_path();
                self.canvas = CanvasState::default();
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
            Err(error) => self.status_msg = error,
        }
    }

    pub fn discard_autosave(&mut self) {
        storage::remove_autosave();
        self.show_recovery_prompt = false;
        self.recovery_info = None;
    }
}
