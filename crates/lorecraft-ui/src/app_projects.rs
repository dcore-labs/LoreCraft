use crate::app::{LoreCraftApp, Screen};
use crate::canvas::CanvasState;
use crate::graph::{LoreCraftProject, NodeKind};
use crate::storage;
use std::path::PathBuf;

impl LoreCraftApp {
    pub fn add_branch(&mut self, src: u64, kind: NodeKind) -> Option<u64> {
        if self.project.node(src).is_some_and(|node| node.kind == NodeKind::TitlePage)
            && !matches!(kind, NodeKind::Scene | NodeKind::Chapter | NodeKind::Comment)
        {
            return None;
        }
        let below = self.canvas.node_rects.get(&src).map(|rect| rect.height() / self.project.zoom.max(0.01) + 50.0).unwrap_or(300.0);
        let branch = crate::i18n::t(self.lang, "node.branch");
        let title = crate::i18n::node_label(kind, self.lang);
        let spine_child = self.project.node(src).and_then(|node| {
            node.outputs
                .iter()
                .filter_map(|port| port.target)
                .filter_map(|id| self.project.node(id))
                .find(|child| child.kind.is_spine())
                .map(|child| (child.id, child.kind))
        });
        let title_chapter = kind == NodeKind::Chapter && self.project.node(src).is_some_and(|node| node.kind == NodeKind::TitlePage);
        let created = if kind == NodeKind::Option {
            self.project.add_option_to_choice(src, below, branch, title)
        } else if kind.is_spine() && kind != NodeKind::End && !title_chapter && spine_child.is_some() {
            if let Some((next_id, _)) = spine_child {
                self.project.insert_node_between(src, next_id, kind, below, branch, title)
            } else {
                None
            }
        } else {
            let plot_child = self.project.node(src).is_some_and(|node| {
                node.outputs.iter().filter_map(|port| port.target).filter_map(|id| self.project.node(id)).any(|child| child.kind.is_spine())
            });
            if kind != NodeKind::Scene || !plot_child {
                let option_title = crate::i18n::node_label(NodeKind::Option, self.lang);
                self.project.add_typed_branch_with_option_title(src, kind, below, branch, title, option_title)
            } else {
                None
            }
        };
        if created.is_some() {
            self.canvas.reset_layout_cache();
            let heights = self.canvas.layout_heights(&self.project, self.reading_mode);
            crate::layout::auto_layout_with_heights(&mut self.project, &heights, self.reading_mode, crate::node_ui::layout_metrics());
        }
        created
    }

    pub fn create_new_project(&mut self) {
        self.project = LoreCraftProject::new_empty(crate::i18n::t(self.lang, "tab.untitled"));
        if let Some(scene) = self.project.nodes.iter_mut().find(|node| node.kind == NodeKind::Scene) {
            scene.title = format!("{} 1", crate::i18n::t(self.lang, "node.scene"));
        }
        crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
        self.project_path = None;
        self.canvas = CanvasState::default();
        self.activate_first_node();
        self.reset_history();
        if !self.show_recovery_prompt {
            storage::remove_autosave();
        }
        self.last_autosave = std::time::Instant::now();
        self.screen = Screen::Editor;
        self.status_msg = crate::i18n::t(self.lang, "status.new_unsaved").to_string();
        self.mark_saved_snapshot();
        self.has_open_project = true;
        self.focus_mode = false;
        self.playtest.open = false;
    }

    pub fn open_project_dialog(&mut self) {
        if let Some(path) = storage::pick_open_project_path() {
            self.open_project_from_path(path);
        }
    }

    pub fn open_project_from_path(&mut self, path: PathBuf) {
        match storage::load_project(&path) {
            Ok(project) => {
                storage::add_recent(&path);
                self.recent_files = storage::load_recent();
                self.project = project;
                crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
                self.project_path = Some(path);
                self.canvas = CanvasState::default();
                self.activate_first_node();
                self.screen = Screen::Editor;
                self.status_msg = crate::i18n::t(self.lang, "status.opened").to_string();
                self.mark_saved_snapshot();
                self.reset_history();
                self.last_autosave = std::time::Instant::now();
                if !self.show_recovery_prompt {
                    storage::remove_autosave();
                }
                self.has_open_project = true;
                self.focus_mode = false;
                self.playtest.open = false;
            }
            Err(err) => self.status_msg = err,
        }
    }

    pub fn save_current_project(&mut self) -> bool {
        let (path, is_new) = match &self.project_path {
            Some(p) => (p.clone(), false),
            None => match storage::pick_new_project_path(
                self.project
                    .nodes
                    .iter()
                    .find(|node| node.kind == NodeKind::TitlePage)
                    .and_then(|node| node.title_page.as_ref())
                    .map(|meta| meta.title.trim())
                    .filter(|title| !title.is_empty())
                    .unwrap_or(&self.project.project_name),
            ) {
                Some(p) => (p, true),
                None => return false,
            },
        };
        if is_new {
            self.project.project_name =
                path.file_stem().and_then(|s| s.to_str()).unwrap_or_else(|| crate::i18n::t(self.lang, "tab.untitled")).to_string();
        }
        match storage::save_project(&path, &self.project) {
            Ok(()) => {
                if is_new {
                    storage::add_recent(&path);
                    self.recent_files = storage::load_recent();
                    self.project_path = Some(path.clone());
                }
                let name = path.file_name().map(|s| s.to_string_lossy()).unwrap_or_else(|| path.to_string_lossy());
                self.status_msg = format!("{}: {}", crate::i18n::t(self.lang, "status.saved"), name);
                self.mark_saved_snapshot();
                if !self.show_recovery_prompt {
                    storage::remove_autosave();
                }
                true
            }
            Err(err) => {
                self.status_msg = err;
                false
            }
        }
    }

    pub fn mark_saved_snapshot(&mut self) {
        self.saved_project = Some(self.project.clone());
    }

    pub fn is_dirty(&self) -> bool {
        self.has_open_project
            && !self
                .saved_project
                .as_ref()
                .is_some_and(|saved| self.project.same_content(saved) && self.project.pan == saved.pan && self.project.zoom == saved.zoom)
    }
}

#[cfg(test)]
mod dirty_tests {
    use super::*;
    use crate::characters::{Character, StateChange, StateOp};
    use crate::graph::OptionMode;
    #[test]
    fn position_change_does_not_make_project_dirty() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("test"), has_open_project: true, ..Default::default() };
        app.mark_saved_snapshot();
        app.project.nodes[0].pos = [42.0, 84.0];
        assert!(!app.is_dirty());
    }

    #[test]
    fn all_project_edits_are_dirty() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("test"), has_open_project: true, ..Default::default() };
        app.project.characters.push(Character {
            id: 42,
            name: "Ada".into(),
            role: "Guide".into(),
            age: "30".into(),
            color: [1, 2, 3],
            vars: Vec::new(),
            icon: None,
            icon_hidden: false,
        });
        app.mark_saved_snapshot();
        let original = app.project.clone();
        let edits: &[fn(&mut LoreCraftProject)] = &[
            |p| {
                if let Some(meta) = p.nodes[0].title_page.as_mut() {
                    meta.author = "Author".into();
                    meta.draft_date = "Date".into();
                    meta.contact = "Contact".into();
                    meta.logline = "Logline".into();
                }
            },
            |p| p.nodes[0].location = "Harbor".into(),
            |p| p.nodes[0].state_changes.push(StateChange { character_id: 42, key: "mood".into(), op: StateOp::Set, value: "calm".into() }),
            |p| p.nodes[0].option_mode = OptionMode::Branch,
            |p| p.nodes[0].redirect_target = Some(2),
            |p| p.nodes[0].comment_note = Some("Review note".into()),
            |p| p.nodes[0].comment_hidden = true,
            |p| p.project_name = "Renamed".into(),
            |p| p.characters[0].name = "Bea".into(),
            |p| p.characters[0].age = "31".into(),
            |p| p.characters[0].icon = Some(vec![123]),
        ];
        for edit in edits {
            app.project = original.clone();
            edit(&mut app.project);
            assert!(app.is_dirty());
        }
    }
}
