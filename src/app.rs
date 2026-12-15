use crate::canvas::CanvasState;
use crate::fonts::{self, AppFont};
use crate::graph::{GraphNode, LoreCraftProject, NodeKind};
use crate::i18n::{load_prefs, Lang};
use crate::storage;
use crate::timer::SprintTimer;
use eframe::egui;
use std::path::PathBuf;

#[derive(PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Editor,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Scene,
    QuestBranch,
    Dialogue,
    LoreWorld,
}

#[derive(Clone, PartialEq, Eq)]
pub enum PendingAction {
    CloseProject,
    ExitApp,
    NewProject,
    OpenProjectDialog,
    OpenRecent(PathBuf),
    NewPreset(Preset),
}

pub struct LoreCraftApp {
    pub screen: Screen,
    pub project: LoreCraftProject,
    pub project_path: Option<PathBuf>,
    pub recent_files: Vec<PathBuf>,
    pub active_id: Option<u64>,
    pub canvas: CanvasState,
    pub sprint: SprintTimer,
    pub status_msg: String,
    pub current_font: AppFont,
    pub lang: Lang,
    pub show_preferences: bool,
    pub mascot_texture: Option<egui::TextureHandle>,
    pub saved_nodes: Vec<GraphNode>,
    pub saved_project_name: String,
    pub pending_action: Option<PendingAction>,
    pub allow_close: bool,
    pub has_open_project: bool,
    pub focus_mode: bool,
    pub playtest: crate::playtest::PlaytestState,
}

impl Default for LoreCraftApp {
    fn default() -> Self {
        let prefs = load_prefs();
        let lang = prefs.lang;
        let project = LoreCraftProject::new_empty(crate::i18n::t(lang, "node.scene"));
        let active_id = project.nodes.first().map(|n| n.id);
        Self {
            screen: Screen::Welcome,
            project,
            project_path: None,
            recent_files: storage::load_recent(),
            active_id,
            canvas: CanvasState::default(),
            sprint: SprintTimer::default(),
            status_msg: crate::i18n::t(lang, "status.ready").to_string(),
            current_font: prefs.font,
            lang: prefs.lang,
            show_preferences: false,
            mascot_texture: None,
            saved_nodes: Vec::new(),
            saved_project_name: String::new(),
            pending_action: None,
            allow_close: false,
            has_open_project: false,
            focus_mode: false,
            playtest: Default::default(),
        }
    }
}

impl LoreCraftApp {
    fn activate_first_node(&mut self) {
        self.active_id = self.project.nodes.first().map(|n| n.id);
    }

    pub fn create_new_project(&mut self) {
        self.project = LoreCraftProject::new_empty(crate::i18n::t(self.lang, "tab.untitled"));
        self.project_path = None;
        self.canvas = CanvasState::default();
        self.activate_first_node();
        self.project.nodes.get_mut(0).map(|n| {
            n.title = if self.lang == crate::i18n::Lang::En {
                "Scene 1"
            } else {
                "Сцена 1"
            }
            .to_string();
        });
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
                self.project_path = Some(path);
                self.canvas = CanvasState::default();
                self.activate_first_node();
                self.screen = Screen::Editor;
                self.status_msg = crate::i18n::t(self.lang, "status.opened").to_string();
                self.mark_saved_snapshot();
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
            None => match storage::pick_new_project_path() {
                Some(p) => (p, true),
                None => return false,
            },
        };
        if is_new {
            self.project.project_name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Проект")
                .to_string();
        }
        match storage::save_project(&path, &self.project) {
            Ok(()) => {
                if is_new {
                    storage::add_recent(&path);
                    self.recent_files = storage::load_recent();
                    self.project_path = Some(path.clone());
                }
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("проект.lorecraft");
                self.status_msg =
                    format!("{}: {}", crate::i18n::t(self.lang, "status.saved"), name);
                self.mark_saved_snapshot();
                true
            }
            Err(err) => {
                self.status_msg = err;
                false
            }
        }
    }

    pub fn mark_saved_snapshot(&mut self) {
        self.saved_nodes = self.project.nodes.clone();
        self.saved_project_name = self.project.project_name.clone();
    }

    pub fn is_dirty(&self) -> bool {
        self.has_open_project
            && (self.project.nodes != self.saved_nodes
                || self.project.project_name != self.saved_project_name)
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
        self.canvas = CanvasState::default();
        self.activate_first_node();
        self.status_msg = crate::i18n::t(self.lang, "status.closed").to_string();
        self.screen = Screen::Welcome;
        self.has_open_project = false;
        self.focus_mode = false;
        self.playtest.open = false;
    }

    pub fn delete_active_node(&mut self) {
        let Some(id) = self.active_id else {
            return;
        };
        if self.project.nodes.len() <= 1 {
            return;
        }
        self.project.nodes.retain(|n| n.id != id);
        for n in &mut self.project.nodes {
            for p in &mut n.outputs {
                if p.target == Some(id) {
                    p.target = None;
                }
            }
        }
        self.active_id = self.project.nodes.first().map(|n| n.id);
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
        self.project_path = None;
        self.canvas = CanvasState::default();
        self.activate_first_node();
        self.screen = Screen::Editor;
        self.status_msg = crate::i18n::t(self.lang, "status.new_unsaved").to_string();
        self.mark_saved_snapshot();
        self.has_open_project = true;
    }

    pub fn active_node(&self) -> Option<&GraphNode> {
        self.active_id.and_then(|id| self.project.node(id))
    }

    pub fn active_node_mut(&mut self) -> Option<&mut GraphNode> {
        let id = self.active_id?;
        self.project.node_mut(id)
    }

    #[allow(dead_code)]
    pub fn select_and_center(&mut self, id: u64) {
        self.active_id = Some(id);
        self.canvas.pending_center_id = Some(id);
    }

    pub fn center_active(&mut self) {
        self.canvas.pending_center_active = true;
    }

    pub fn cycle_font(&mut self, ctx: &egui::Context) {
        self.current_font = self.current_font.next();
        fonts::apply_font(ctx, self.current_font);
        self.status_msg = format!("Шрифт: {}", self.current_font.label());
    }

    pub fn word_count_and_read_time(&self) -> (usize, usize) {
        let Some(node) = self.active_node() else {
            return (0, 0);
        };
        let words = node.content.split_whitespace().count();
        let minutes = if words == 0 { 0 } else { (words + 179) / 180 };
        (words, minutes)
    }
}
