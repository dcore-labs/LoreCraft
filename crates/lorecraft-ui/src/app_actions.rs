use crate::app::{FocusMode, LoreCraftApp, PendingAction, Preset, Screen};
use crate::canvas::CanvasState;
use crate::graph::{infer_material_kind, LoreCraftProject, NodeKind, WorkspaceProfile};
use crate::storage;
use eframe::egui;
use std::path::PathBuf;

/// Returns comment node ids in deterministic project index order.
pub fn ordered_comment_ids(project: &LoreCraftProject) -> Vec<u64> {
    project.nodes.iter().filter(|node| node.kind == NodeKind::Comment).map(|node| node.id).collect()
}

/// Finds the next or previous comment in deterministic order, wrapping at both ends.
pub fn comment_navigation_target(project: &LoreCraftProject, current: Option<u64>, forward: bool) -> Option<u64> {
    let ids = ordered_comment_ids(project);
    if ids.is_empty() {
        return None;
    }
    if ids.len() == 1 {
        return Some(ids[0]);
    }
    let current_index = current.and_then(|id| ids.iter().position(|candidate| *candidate == id));
    let next_index = match (current_index, forward) {
        (Some(index), true) => (index + 1) % ids.len(),
        (Some(index), false) => (index + ids.len() - 1) % ids.len(),
        (None, true) => 0,
        (None, false) => ids.len() - 1,
    };
    Some(ids[next_index])
}

impl LoreCraftApp {
    pub fn has_comments(&self) -> bool {
        self.project.nodes.iter().any(|node| node.kind == NodeKind::Comment)
    }

    pub fn navigate_comment(&mut self, forward: bool) {
        if let Some(id) = comment_navigation_target(&self.project, self.active_id, forward) {
            self.active_id = Some(id);
            self.canvas.pending_smooth_center_id = Some(id);
        }
    }

    pub fn set_reading_mode(&mut self, enabled: bool) {
        if self.reading_mode == enabled {
            return;
        }
        self.reading_mode = enabled;
        if enabled {
            self.editing_drawing_id = None;
            self.history.end_scope();
        }
        let hidden = if enabled { self.project.hidden_in_reading_mode() } else { Default::default() };
        let heights = self.canvas.layout_heights(&self.project, self.reading_mode);
        crate::layout::auto_layout_filtered(&mut self.project, &heights, &hidden, self.reading_mode, crate::node_ui::layout_metrics());
        self.canvas.invalidate_layout();
    }

    pub fn toggle_reading_mode(&mut self) {
        self.set_reading_mode(!self.reading_mode);
    }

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
            self.open_new_project_dialog();
        }
    }

    pub fn open_new_project_dialog(&mut self) {
        self.new_project_profile = WorkspaceProfile::default();
        self.new_project_title.clear();
        self.new_project_author.clear();
        self.show_new_project_dialog = true;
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
            PendingAction::NewProject => self.open_new_project_dialog(),
            PendingAction::OpenProjectDialog => self.open_project_dialog(),
            PendingAction::OpenRecent(path) => self.open_project_from_path(path),
            PendingAction::NewPreset(preset) => self.create_preset_project(preset),
        }
    }

    pub fn back_to_welcome(&mut self) {
        self.audio.stop();
        self.sprint.stop();
        self.focus_mode = false;
        self.editing_drawing_id = None;
        self.history.end_scope();
        self.playtest.open = false;
        self.recent_files = storage::load_recent();
        self.screen = Screen::Welcome;
    }

    pub fn close_project(&mut self) {
        self.audio.stop();
        self.pending_action = None;
        self.project_path = None;
        self.project = LoreCraftProject::new_empty(crate::i18n::t(self.lang, "node.scene"));
        if !self.show_recovery_prompt {
            storage::remove_autosave();
        }
        self.canvas = CanvasState::default();
        self.canvas.prime_story_content(&self.project);
        self.activate_first_node();
        self.reset_history();
        self.status_msg = crate::i18n::t(self.lang, "status.closed").to_string();
        self.screen = Screen::Welcome;
        self.has_open_project = false;
        self.focus_mode = false;
        self.editing_drawing_id = None;
        self.history.end_scope();
        self.playtest.open = false;
    }

    pub fn start_drawing_edit(&mut self, drawing_id: u64) {
        if !self.project.node(drawing_id).is_some_and(|node| node.kind == NodeKind::Drawing) {
            return;
        }
        if self.reading_mode {
            self.set_reading_mode(false);
        }
        self.focus_mode = false;
        self.active_id = Some(drawing_id);
        self.history.begin_scope(&self.project, self.active_id);
        self.editing_drawing_id = Some(drawing_id);
        let anchor = self.project.parent_of(drawing_id).unwrap_or(drawing_id);
        self.canvas.pending_center_margin_id = Some(anchor);
        self.status_msg = crate::i18n::t(self.lang, "drawing.editing").to_string();
    }

    pub fn stop_drawing_edit(&mut self) {
        self.editing_drawing_id = None;
        self.history.end_scope();
    }

    pub fn pick_material_file(&mut self, node_id: u64) {
        if self.project_path.is_none() {
            self.status_msg = crate::i18n::t(self.lang, "material.save_first").to_string();
            return;
        }
        let material_kind = self
            .project
            .node(node_id)
            .map(|node| node.material_kind.or_else(|| node.material_path.as_deref().map(infer_material_kind)).unwrap_or_default())
            .unwrap_or_default();
        let mut dialog = rfd::FileDialog::new();
        for filter in storage::material_file_filters(material_kind) {
            dialog = dialog.add_filter(filter.label, filter.extensions);
        }
        let Some(source) = dialog.pick_file() else {
            return;
        };
        let stored_path = match &self.project_path {
            Some(project_path) => match storage::copy_material_into_project(project_path, &source) {
                Ok(relative) => relative,
                Err(error) => {
                    self.status_msg = error;
                    return;
                }
            },
            None => return,
        };
        let inferred_kind = infer_material_kind(&stored_path);
        if let Some(node) = self.project.node_mut(node_id) {
            node.material_path = Some(stored_path);
            node.material_kind = Some(inferred_kind);
        }
        if self.audio.is_playing().is_some_and(|(playing_id, _)| playing_id == node_id) {
            self.audio.stop();
        }
    }

    fn audio_error_message(&self, error: &str) -> String {
        let key = match error {
            crate::audio::ERROR_MISSING_FILE => crate::audio::ERROR_MISSING_FILE,
            crate::audio::ERROR_UNSUPPORTED_FORMAT => crate::audio::ERROR_UNSUPPORTED_FORMAT,
            crate::audio::ERROR_NO_OUTPUT_DEVICE => crate::audio::ERROR_NO_OUTPUT_DEVICE,
            _ => crate::audio::ERROR_PLAYBACK_FAILED,
        };
        crate::i18n::t(self.lang, key).to_string()
    }

    pub fn play_material_audio(&mut self, node_id: u64) {
        let Some(node) = self.project.node(node_id) else {
            return;
        };
        let stored_path = node.material_path.clone().filter(|path| !path.trim().is_empty());
        let Some(stored_path) = stored_path else {
            self.status_msg = crate::i18n::t(self.lang, crate::audio::ERROR_MISSING_FILE).to_string();
            return;
        };
        let title = node.title.clone();
        let fallback = crate::i18n::node_label(NodeKind::Material, self.lang).to_string();
        let resolved = storage::resolve_material_path(self.project_path.as_deref(), &stored_path);
        let label = crate::audio::material_audio_label(&title, &stored_path, &fallback);
        if let Err(error) = self.audio.play(node_id, label, &resolved) {
            self.status_msg = self.audio_error_message(&error);
        }
    }

    pub fn stop_audio(&mut self) {
        self.audio.stop();
    }

    pub fn toggle_material_audio(&mut self, node_id: u64) {
        if self.audio.is_playing().is_some_and(|(playing_id, _)| playing_id == node_id) {
            self.audio.stop();
        } else {
            self.play_material_audio(node_id);
        }
    }

    pub fn open_material_externally(&mut self, node_id: u64) {
        let Some(stored_path) = self.project.node(node_id).and_then(|node| node.material_path.clone()) else {
            return;
        };
        let resolved = storage::resolve_material_path(self.project_path.as_deref(), &stored_path);
        if !resolved.is_file() {
            self.status_msg = crate::i18n::t(self.lang, "material.missing").to_string();
            return;
        }
        if let Err(error) = storage::open_path_externally(&resolved) {
            self.status_msg = error;
        }
    }

    pub fn create_new_project_with_profile(&mut self, profile: WorkspaceProfile, title: &str, author: &str) {
        self.audio.stop();
        let title = title.trim();
        let author = author.trim();
        let project_name = if title.is_empty() { crate::i18n::t(self.lang, "tab.untitled") } else { title };
        let mut project = LoreCraftProject::new_empty(project_name);
        project.project_name = project_name.to_string();
        project.profile = profile;
        if let Some(title_page) = project.nodes.iter_mut().find(|node| node.kind == NodeKind::TitlePage) {
            if let Some(meta) = title_page.title_page.as_mut() {
                if !title.is_empty() {
                    meta.title = title.to_string();
                }
                if !author.is_empty() {
                    meta.author = author.to_string();
                }
            }
            title_page.sync_title_page_title(crate::i18n::t(self.lang, "node.title_page"));
        }
        if let Some(scene) = project.nodes.iter_mut().find(|node| node.kind == NodeKind::Scene) {
            scene.title = format!("{} 1", crate::i18n::t(self.lang, "node.scene"));
        }
        self.project = project;
        crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
        self.project_path = None;
        self.canvas = CanvasState::default();
        self.canvas.prime_story_content(&self.project);
        self.activate_first_node();
        self.screen = Screen::Editor;
        self.status_msg = crate::i18n::t(self.lang, "status.new_unsaved").to_string();
        self.reset_history();
        self.mark_saved_snapshot();
        self.has_open_project = true;
        self.last_autosave = std::time::Instant::now();
        if !self.show_recovery_prompt {
            storage::remove_autosave();
        }
        self.editing_drawing_id = None;
        self.playtest.open = false;
        if profile.capabilities().starts_in_flow {
            self.focus_mode = true;
            self.focus_view_mode = FocusMode::Flow;
        } else {
            self.focus_mode = false;
            self.focus_view_mode = FocusMode::Single;
        }
    }

    pub fn create_preset_project(&mut self, preset: Preset) {
        self.audio.stop();
        let mut project = LoreCraftProject::new_empty(crate::i18n::t(self.lang, "tab.untitled"));
        if preset == Preset::Chronicle {
            if let Some(title_page) = project.nodes.iter_mut().find(|node| node.kind == NodeKind::TitlePage) {
                let title = crate::i18n::t(self.lang, "template.title");
                title_page.title = title.to_string();
                if let Some(meta) = title_page.title_page.as_mut() {
                    meta.title = title.to_string();
                    meta.author = crate::i18n::t(self.lang, "template.author").to_string();
                    meta.draft_date = crate::i18n::t(self.lang, "template.date").to_string();
                    meta.logline = crate::i18n::t(self.lang, "template.logline").to_string();
                }
            }
            if let Some(chapter) = project.nodes.iter_mut().find(|node| node.kind == NodeKind::Scene) {
                chapter.kind = NodeKind::Chapter;
                chapter.title = crate::i18n::t(self.lang, "template.chapter").to_string();
                chapter.content = crate::i18n::t(self.lang, "template.chapter_subtitle").to_string();
            }
            let chapter_id = project.nodes.iter().find(|node| node.kind == NodeKind::Chapter).map(|node| node.id);
            if let Some(chapter_id) = chapter_id {
                let comment_id = project.add_typed_branch(
                    chapter_id,
                    NodeKind::Comment,
                    300.0,
                    crate::i18n::t(self.lang, "node.branch"),
                    crate::i18n::t(self.lang, "node_kind.comment"),
                );
                if let Some(comment_id) = comment_id {
                    if let Some(comment) = project.node_mut(comment_id) {
                        comment.content = format!(
                            "{} · {} / {}",
                            crate::i18n::t(self.lang, "help.command_palette"),
                            crate::i18n::t(self.lang, "comment.next"),
                            crate::i18n::t(self.lang, "comment.prev"),
                        );
                    }
                }
                let scene_id = project.add_typed_branch(
                    chapter_id,
                    NodeKind::Scene,
                    300.0,
                    crate::i18n::t(self.lang, "node.branch"),
                    crate::i18n::t(self.lang, "template.scene"),
                );
                if let Some(scene_id) = scene_id {
                    if let Some(scene) = project.node_mut(scene_id) {
                        scene.title = crate::i18n::t(self.lang, "template.scene").to_string();
                        scene.location = crate::i18n::t(self.lang, "template.location").to_string();
                        scene.content = crate::i18n::t(self.lang, "template.content").to_string();
                        scene.lore_note = Some(crate::i18n::t(self.lang, "template.lore").to_string());
                        scene.gameplay_note = Some(crate::i18n::t(self.lang, "template.gameplay").to_string());
                        scene.reference_note = Some(crate::i18n::t(self.lang, "template.reference").to_string());
                    }
                    if let Some(quest_id) = project.add_typed_branch(
                        scene_id,
                        NodeKind::Quest,
                        300.0,
                        crate::i18n::t(self.lang, "node.branch"),
                        crate::i18n::t(self.lang, "template.quest"),
                    ) {
                        if let Some(quest) = project.node_mut(quest_id) {
                            quest.content = crate::i18n::t(self.lang, "template.quest_content").to_string();
                        }
                        if let Some(quest_end_id) = project.add_typed_branch(
                            quest_id,
                            NodeKind::End,
                            300.0,
                            crate::i18n::t(self.lang, "node.branch"),
                            crate::i18n::t(self.lang, "template.end_title"),
                        ) {
                            if let Some(quest_end) = project.node_mut(quest_end_id) {
                                quest_end.content = crate::i18n::t(self.lang, "template.end_content").to_string();
                            }
                        }
                    }
                    if let Some(todo_id) = project.add_typed_branch(
                        scene_id,
                        NodeKind::Todo,
                        300.0,
                        crate::i18n::t(self.lang, "node.branch"),
                        crate::i18n::t(self.lang, "template.todo"),
                    ) {
                        if let Some(todo) = project.node_mut(todo_id) {
                            todo.content = crate::i18n::t(self.lang, "template.todo_content").to_string();
                        }
                        if let Some(todo_end_id) = project.add_typed_branch(
                            todo_id,
                            NodeKind::End,
                            300.0,
                            crate::i18n::t(self.lang, "node.branch"),
                            crate::i18n::t(self.lang, "template.end_title"),
                        ) {
                            if let Some(todo_end) = project.node_mut(todo_end_id) {
                                todo_end.content = crate::i18n::t(self.lang, "template.end_content").to_string();
                            }
                        }
                    }
                    let state_id = project.add_typed_branch(
                        scene_id,
                        NodeKind::State,
                        300.0,
                        crate::i18n::t(self.lang, "node.branch"),
                        crate::i18n::t(self.lang, "template.state"),
                    );
                    if let Some(state_id) = state_id {
                        if let Some(state) = project.node_mut(state_id) {
                            state.state_changes = vec![
                                crate::characters::StateChange {
                                    character_id: 1,
                                    key: "clues".to_string(),
                                    op: crate::characters::StateOp::Add,
                                    value: "1".to_string(),
                                },
                                crate::characters::StateChange {
                                    character_id: 1,
                                    key: "trust".to_string(),
                                    op: crate::characters::StateOp::Add,
                                    value: "5".to_string(),
                                },
                                crate::characters::StateChange {
                                    character_id: 2,
                                    key: "suspicion".to_string(),
                                    op: crate::characters::StateOp::Add,
                                    value: "15".to_string(),
                                },
                                crate::characters::StateChange {
                                    character_id: 2,
                                    key: "key".to_string(),
                                    op: crate::characters::StateOp::Set,
                                    value: "yes".to_string(),
                                },
                            ];
                        }
                        let scene2_id = project.add_typed_branch(
                            state_id,
                            NodeKind::Scene,
                            300.0,
                            crate::i18n::t(self.lang, "node.branch"),
                            crate::i18n::t(self.lang, "template.scene"),
                        );
                        if let Some(scene2_id) = scene2_id {
                            if let Some(scene2) = project.node_mut(scene2_id) {
                                scene2.title = crate::i18n::t(self.lang, "template.scene2").to_string();
                                scene2.location = crate::i18n::t(self.lang, "template.scene2_location").to_string();
                                scene2.content = crate::i18n::t(self.lang, "template.scene2_content").to_string();
                            }
                            if let Some(end_id) = project.add_typed_branch(
                                scene2_id,
                                NodeKind::End,
                                300.0,
                                crate::i18n::t(self.lang, "node.branch"),
                                crate::i18n::t(self.lang, "template.end_title"),
                            ) {
                                if let Some(end) = project.node_mut(end_id) {
                                    end.content = crate::i18n::t(self.lang, "template.end_content").to_string();
                                }
                            }
                        }
                    }
                }
            }
            let (mara_icon, thomas_icon) = crate::templates::glass_harbor_icons();
            project.add_character(crate::characters::Character {
                id: 1,
                name: crate::i18n::t(self.lang, "template.character").to_uppercase(),
                role: crate::i18n::t(self.lang, "template.role").to_string(),
                age: "29".to_string(),
                color: [78, 96, 178],
                vars: vec![
                    crate::characters::StateVar { key: "trust".to_string(), value: "50".to_string() },
                    crate::characters::StateVar { key: "clues".to_string(), value: "1".to_string() },
                ],
                icon: Some(mara_icon),
                icon_hidden: false,
            });
            project.add_character(crate::characters::Character {
                id: 2,
                name: crate::i18n::t(self.lang, "template.character2").to_uppercase(),
                role: crate::i18n::t(self.lang, "template.role2").to_string(),
                age: "61".to_string(),
                color: [0, 170, 140],
                vars: vec![
                    crate::characters::StateVar { key: "suspicion".to_string(), value: "20".to_string() },
                    crate::characters::StateVar { key: "key".to_string(), value: "no".to_string() },
                ],
                icon: Some(thomas_icon),
                icon_hidden: false,
            });
        }
        self.project = project;
        crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
        self.project_path = None;
        self.canvas = CanvasState::default();
        self.canvas.prime_story_content(&self.project);
        self.activate_first_node();
        self.screen = Screen::Editor;
        self.status_msg = crate::i18n::t(self.lang, "status.new_unsaved").to_string();
        self.mark_saved_snapshot();
        self.reset_history();
        self.has_open_project = true;
        self.last_autosave = std::time::Instant::now();
        if !self.show_recovery_prompt {
            storage::remove_autosave();
        }
        self.editing_drawing_id = None;
        self.playtest.open = false;
        self.focus_mode = true;
        self.focus_view_mode = FocusMode::Flow;
    }
}

#[cfg(test)]
mod reading_mode_tests {
    use super::*;
    use crate::graph::{LoreCraftProject, NodeKind, OutputPort};

    fn connect(project: &mut LoreCraftProject, from: u64, to: u64) {
        let id = project.alloc_id();
        project.node_mut(from).unwrap().outputs.push(OutputPort { id, label: String::new(), target: Some(to) });
    }

    #[test]
    fn toggling_reading_mode_relayouts_immediately() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("test"), ..Default::default() };
        let root = app.project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let side = app.project.add_node(NodeKind::Lore, "Side", [0.0, 0.0]);
        let next = app.project.add_node(NodeKind::Scene, "Next", [0.0, 0.0]);
        connect(&mut app.project, root, side);
        connect(&mut app.project, root, next);
        let comment = app.project.add_typed_branch(root, NodeKind::Comment, 300.0, "Branch", "Comment").unwrap();
        app.project.node_mut(comment).unwrap().content = "Reviewer note".into();
        app.project.node_mut(root).unwrap().gameplay_note = Some("Gameplay note".into());
        crate::layout::auto_layout(&mut app.project, false, crate::node_ui::layout_metrics());
        let side_x_with_comment = app.project.node(side).unwrap().pos[0];
        let comment_y = app.project.node(comment).unwrap().pos[1];
        let root_y = app.project.node(root).unwrap().pos[1];
        assert_eq!(comment_y, root_y);
        app.set_reading_mode(true);
        let side_x_reading = app.project.node(side).unwrap().pos[0];
        assert!(side_x_reading < side_x_with_comment);
        app.set_reading_mode(false);
        assert_eq!(app.project.node(side).unwrap().pos[0], side_x_with_comment);
    }
}

#[cfg(test)]
mod comment_navigation_tests {
    use super::*;
    use crate::graph::{LoreCraftProject, NodeKind};

    #[test]
    fn comment_navigation_returns_none_for_empty_project() {
        let project = LoreCraftProject::new_empty("empty");
        assert_eq!(comment_navigation_target(&project, None, true), None);
        assert_eq!(comment_navigation_target(&project, None, false), None);
    }

    #[test]
    fn comment_navigation_returns_the_only_comment_from_either_direction() {
        let mut project = LoreCraftProject::new_empty("single");
        let comment = project.add_node(NodeKind::Comment, "Only note", [0.0, 0.0]);
        assert_eq!(comment_navigation_target(&project, None, true), Some(comment));
        assert_eq!(comment_navigation_target(&project, None, false), Some(comment));
        assert_eq!(comment_navigation_target(&project, Some(comment), true), Some(comment));
        assert_eq!(comment_navigation_target(&project, Some(comment), false), Some(comment));
    }

    #[test]
    fn comment_navigation_wraps_in_project_index_order() {
        let mut project = LoreCraftProject::new_empty("multiple");
        let first = project.add_node(NodeKind::Comment, "First", [0.0, 0.0]);
        let _scene = project.add_node(NodeKind::Scene, "Between", [0.0, 0.0]);
        let second = project.add_node(NodeKind::Comment, "Second", [0.0, 0.0]);
        let third = project.add_node(NodeKind::Comment, "Third", [0.0, 0.0]);

        assert_eq!(comment_navigation_target(&project, Some(first), true), Some(second));
        assert_eq!(comment_navigation_target(&project, Some(second), true), Some(third));
        assert_eq!(comment_navigation_target(&project, Some(third), true), Some(first));
        assert_eq!(comment_navigation_target(&project, Some(first), false), Some(third));
        assert_eq!(comment_navigation_target(&project, Some(third), false), Some(second));
        assert_eq!(comment_navigation_target(&project, None, true), Some(first));
        assert_eq!(comment_navigation_target(&project, None, false), Some(third));
    }
}
