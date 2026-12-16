use crate::app::{LoreCraftApp, PendingAction, Preset, Screen};
use crate::canvas::CanvasState;
use crate::graph::{LoreCraftProject, NodeKind};
use crate::storage;
use eframe::egui;
use std::path::PathBuf;

impl LoreCraftApp {
    pub fn request_close_project(&mut self) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::CloseProject);
        } else {
            self.close_project();
        }
    }

    pub fn request_new_project(&mut self) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::NewProject);
        } else {
            self.create_new_project();
        }
    }

    pub fn request_open_dialog(&mut self) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::OpenProjectDialog);
        } else {
            self.open_project_dialog();
        }
    }

    pub fn request_open_path(&mut self, path: PathBuf) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::OpenRecent(path));
        } else {
            self.open_project_from_path(path);
        }
    }

    pub fn request_preset(&mut self, preset: Preset) {
        if self.is_dirty() {
            self.pending_action = Some(PendingAction::NewPreset(preset));
        } else {
            self.create_preset_project(preset);
        }
    }

    pub fn apply_pending(&mut self, action: PendingAction, ctx: &egui::Context) {
        match action {
            PendingAction::CloseProject => self.close_project(),
            PendingAction::ExitApp => {
                self.allow_close = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            PendingAction::NewProject => self.create_new_project(),
            PendingAction::OpenProjectDialog => self.open_project_dialog(),
            PendingAction::OpenRecent(path) => self.open_project_from_path(path),
            PendingAction::NewPreset(preset) => self.create_preset_project(preset),
        }
    }

    pub fn back_to_welcome(&mut self) {
        self.sprint.stop();
        self.focus_mode = false;
        self.playtest.open = false;
        self.recent_files = storage::load_recent();
        self.screen = Screen::Welcome;
    }

    pub fn close_project(&mut self) {
        self.pending_action = None;
        self.project_path = None;
        self.project = LoreCraftProject::new_empty(crate::i18n::t(self.lang, "node.scene"));
        storage::remove_autosave();
        self.canvas = CanvasState::default();
        self.activate_first_node();
        self.reset_history();
        self.status_msg = crate::i18n::t(self.lang, "status.closed").to_string();
        self.screen = Screen::Welcome;
        self.has_open_project = false;
        self.focus_mode = false;
        self.playtest.open = false;
    }

    pub fn create_preset_project(&mut self, preset: Preset) {
        let mut project = LoreCraftProject::new_empty(crate::i18n::t(self.lang, "tab.untitled"));
        if let Some(n) = project.nodes.get_mut(0) {
            match preset {
                Preset::Scene => {
                    n.title = if self.lang == crate::i18n::Lang::En {
                        "Scene 1"
                    } else {
                        "Сцена 1"
                    }
                    .to_string()
                }
                Preset::QuestBranch => {
                    n.title = crate::i18n::t(self.lang, "node.scene").to_string()
                }
                Preset::Dialogue => {
                    n.kind = NodeKind::Dialogue;
                    n.title = crate::i18n::t(self.lang, "node.dialogue").to_string();
                }
                Preset::LoreWorld => {
                    n.kind = NodeKind::Lore;
                    n.title = crate::i18n::t(self.lang, "node.lore").to_string();
                }
            }
        }
        if matches!(preset, Preset::QuestBranch | Preset::Dialogue) {
            let src = project.nodes[0].id;
            if let Some(new_id) = project.add_branch(
                src,
                300.0,
                if self.lang == crate::i18n::Lang::En {
                    "Branch"
                } else {
                    "Ветка"
                },
                crate::i18n::t(self.lang, "node.scene"),
            ) {
                if let Some(n) = project.node_mut(new_id) {
                    match preset {
                        Preset::QuestBranch => {
                            n.kind = NodeKind::Quest;
                            n.title = crate::i18n::t(self.lang, "node.quest").to_string();
                        }
                        Preset::Dialogue => {
                            n.kind = NodeKind::Dialogue;
                            n.title = crate::i18n::t(self.lang, "node.dialogue").to_string();
                        }
                        _ => {}
                    }
                }
            }
        }
        self.project = project;
        crate::layout::auto_layout(&mut self.project, self.reading_mode);
        self.project_path = None;
        self.canvas = CanvasState::default();
        self.activate_first_node();
        self.screen = Screen::Editor;
        self.status_msg = crate::i18n::t(self.lang, "status.new_unsaved").to_string();
        self.mark_saved_snapshot();
        self.reset_history();
        self.has_open_project = true;
        self.last_autosave = std::time::Instant::now();
        storage::remove_autosave();
    }
}
