use crate::canvas::CanvasState;
use crate::fonts::{self, AppFont};
use crate::graph::{GraphNode, LoreCraftProject};
use crate::history::HistoryState;
use crate::i18n::{load_prefs, Lang};
use crate::storage;
use crate::timer::SprintTimer;
use eframe::egui;
use std::collections::HashSet;
use std::path::PathBuf;
use std::time::Instant;

#[derive(PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Editor,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum LeftTab { #[default] Tree, Characters }

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum IconTool { #[default] Brush, Fill, Eraser }

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Chronicle,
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
    pub collapsed_nodes: HashSet<u64>,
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
    pub reading_mode: bool,
    pub playtest: crate::playtest::PlaytestState,
    pub history: HistoryState,
    pub last_autosave: Instant,
    pub show_recovery_prompt: bool,
    pub recovery_info: Option<(String, usize)>,
    pub create_node_open: bool,
    pub left_tab: LeftTab,
    pub selected_character: Option<u64>,
    pub icon_tool: IconTool,
    pub show_story_bible: bool,
    pub bible_tab: crate::story_bible::BibleTab,
    pub bible_query: String,
}

impl Default for LoreCraftApp {
    fn default() -> Self {
        let prefs = load_prefs();
        let lang = prefs.lang;
        let project = LoreCraftProject::new_empty(crate::i18n::t(lang, "node.scene"));
        let active_id = project.nodes.first().map(|n| n.id);
        let history = HistoryState::new(&project.nodes, active_id, project.next_id);
        Self {
            screen: Screen::Welcome,
            project,
            project_path: None,
            recent_files: storage::load_recent(),
            active_id,
            collapsed_nodes: HashSet::new(),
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
            reading_mode: false,
            playtest: Default::default(),
            history,
            last_autosave: Instant::now(),
            show_recovery_prompt: storage::autosave_exists(),
            recovery_info: storage::autosave_info().map(|(name, count)| {
                let name = if name == "tab.untitled" { crate::i18n::t(lang, "tab.untitled").to_string() } else { name };
                (name, count)
            }),
            create_node_open: false,
            left_tab: LeftTab::Tree,
            selected_character: None,
            icon_tool: IconTool::Brush,
            show_story_bible: false,
            bible_tab: crate::story_bible::BibleTab::All,
            bible_query: String::new(),
        }
    }
}

impl LoreCraftApp {
    pub(crate) fn activate_first_node(&mut self) {
        self.active_id = self.project.nodes.first().map(|n| n.id);
        self.canvas.reset_layout_cache();
        crate::layout::auto_layout_with_heights(&mut self.project, &self.canvas.node_heights, self.reading_mode);
    }

    pub fn delete_active_node(&mut self) {
        let Some(id) = self.active_id else {
            return;
        };
        if self.project.node(id).is_some_and(|node| !node.is_deletable()) {
            return;
        }
        if self.project.nodes.len() <= 1 {
            return;
        }
        // Preserve a plot continuation when removing an intermediate spine node.
        let continuation = self.project.node(id).and_then(|node| {
            if !node.kind.is_spine() {
                return None;
            }
            let parent = self.project.nodes.iter().find_map(|candidate| {
                if !candidate.kind.is_spine() {
                    return None;
                }
                candidate.outputs.iter().any(|p| p.target == Some(id)).then_some(candidate.id)
            })?;
            let next = node.outputs.iter().filter_map(|p| p.target).find(|target| self.project.node(*target).is_some_and(|n| n.kind.is_spine()))?;
            Some((parent, next))
        });
        if let Some((parent, next)) = continuation {
            if let Some(port) = self.project.node_mut(parent).and_then(|n| n.outputs.iter_mut().find(|p| p.target == Some(id))) {
                port.target = Some(next);
            }
        }
        self.project.nodes.retain(|n| n.id != id);
        for n in &mut self.project.nodes {
            for p in &mut n.outputs {
                if p.target == Some(id) {
                    p.target = None;
                }
            }
        }
        crate::layout::auto_layout(&mut self.project, self.reading_mode);
        self.active_id = self.project.nodes.first().map(|n| n.id);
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
        self.status_msg = format!("{}: {}", crate::i18n::t(self.lang, "prefs.font"), self.current_font.label());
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
