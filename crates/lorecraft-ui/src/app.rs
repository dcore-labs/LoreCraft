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
pub enum LeftTab {
    #[default]
    Tree,
    Characters,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum FocusMode {
    #[default]
    Single,
    Flow,
    Script,
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum IconTool {
    #[default]
    Brush,
    Fill,
    Eraser,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    Chronicle,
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
    pub theme_mode: crate::theme::ThemeMode,
    pub edge_style: crate::canvas_draw::EdgeStyle,
    pub show_preferences: bool,
    pub show_about: bool,
    pub show_export_options: bool,
    pub export_format: crate::export::ExportFormat,
    pub export_include_comments: bool,
    pub export_include_todos: bool,
    pub export_chapter_filter: bool,
    pub export_chapter_start: usize,
    pub export_chapter_end: usize,
    pub mascot_texture: Option<egui::TextureHandle>,
    pub saved_project: Option<LoreCraftProject>,
    pub pending_action: Option<PendingAction>,
    pub allow_close: bool,
    pub has_open_project: bool,
    pub focus_mode: bool,
    pub pending_open_dialogue_focus: bool,
    pub focus_view_mode: FocusMode,
    pub editing_drawing_id: Option<u64>,
    pub reading_mode: bool,
    pub show_structure: bool,
    pub playtest: crate::playtest::PlaytestState,
    pub audio: crate::audio::AudioPlayer,
    pub history: HistoryState,
    pub last_autosave: Instant,
    pub show_recovery_prompt: bool,
    pub recovery_info: Option<(String, usize)>,
    pub create_node_open: bool,
    pub left_tab: LeftTab,
    pub selected_character: Option<u64>,
    pub icon_tool: IconTool,
    pub show_story_bible: bool,
    pub show_minimap: bool,
    pub command_palette_open: bool,
    pub command_palette_query: String,
    pub command_palette_selected: usize,
    pub bible_tab: crate::story_bible::BibleTab,
    pub bible_query: String,
    pub bible_comment_author: String,
    pub bible_comment_date: String,
    pub show_new_project_dialog: bool,
    pub new_project_profile: crate::graph::WorkspaceProfile,
    pub new_project_title: String,
    pub new_project_author: String,
    pub file_stamp: Option<storage::FileStamp>,
    pub last_file_check: Instant,
    pub external_change_pending: bool,
    pub suppress_external_prompt: bool,
}

impl Default for LoreCraftApp {
    fn default() -> Self {
        let prefs = load_prefs();
        let lang = prefs.lang;
        let project = LoreCraftProject::new_empty(crate::i18n::t(lang, "node.scene"));
        let active_id = project.nodes.first().map(|n| n.id);
        let history = HistoryState::new(&project, active_id);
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
            theme_mode: prefs.theme,
            edge_style: prefs.edge_style,
            show_preferences: false,
            show_about: false,
            show_export_options: false,
            export_format: crate::export::ExportFormat::Markdown,
            export_include_comments: false,
            export_include_todos: false,
            export_chapter_filter: false,
            export_chapter_start: 0,
            export_chapter_end: 0,
            mascot_texture: None,
            saved_project: None,
            pending_action: None,
            allow_close: false,
            has_open_project: false,
            focus_mode: false,
            pending_open_dialogue_focus: false,
            focus_view_mode: FocusMode::default(),
            editing_drawing_id: None,
            reading_mode: false,
            show_structure: false,
            playtest: Default::default(),
            audio: crate::audio::AudioPlayer::default(),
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
            show_minimap: false,
            command_palette_open: false,
            command_palette_query: String::new(),
            command_palette_selected: 0,
            bible_tab: crate::story_bible::BibleTab::All,
            bible_query: String::new(),
            bible_comment_author: String::new(),
            bible_comment_date: String::new(),
            show_new_project_dialog: false,
            new_project_profile: crate::graph::WorkspaceProfile::default(),
            new_project_title: String::new(),
            new_project_author: String::new(),
            file_stamp: None,
            last_file_check: Instant::now(),
            external_change_pending: false,
            suppress_external_prompt: false,
        }
    }
}

impl LoreCraftApp {
    pub(crate) fn activate_first_node(&mut self) {
        self.active_id = self.project.nodes.first().map(|n| n.id);
        self.canvas.reset_layout_cache();
        let heights = self.canvas.layout_heights(&self.project, self.reading_mode);
        crate::layout::auto_layout_with_heights(&mut self.project, &heights, self.reading_mode, crate::node_ui::layout_metrics());
    }

    pub fn delete_active_node(&mut self) {
        let Some(id) = self.active_id else {
            return;
        };
        if !self.project.can_delete_node(id) {
            return;
        }
        // Calculate orphans before delete (for warning)
        let orphaned = self.project.orphaned_nodes_after_delete(id);
        if !self.project.delete_node(id) {
            return;
        }
        if self.audio.is_playing().is_some_and(|(playing_id, _)| playing_id == id) {
            self.audio.stop();
        }
        if self.editing_drawing_id == Some(id) {
            self.editing_drawing_id = None;
            self.history.end_scope();
        }
        // Layout with the same measured heights the canvas uses so the next frame
        // does not produce layout-only position changes that history mistakes for
        // a pointer-gesture edit (which would add an extra undo step on click/pan).
        let heights = self.canvas.layout_heights(&self.project, self.reading_mode);
        crate::layout::auto_layout_with_heights(&mut self.project, &heights, self.reading_mode, crate::node_ui::layout_metrics());
        self.canvas.invalidate_layout();
        self.active_id = self.project.nodes.first().map(|n| n.id);
        self.history.record(&self.project, self.active_id);
        if !orphaned.is_empty() {
            self.status_msg = crate::i18n::t(self.lang, "delete.orphaned_warning").replace("{count}", &orphaned.len().to_string());
        }
    }

    /// Reset export options to compact defaults and open the export modal.
    pub fn start_export_options(&mut self) {
        self.export_format = crate::export::ExportFormat::from_profile(self.project.profile);
        self.export_include_comments = false;
        self.export_include_todos = false;
        self.export_chapter_filter = false;
        self.export_chapter_start = 0;
        self.export_chapter_end = 0;
        self.show_export_options = true;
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
        if self.canvas.pending_center_top_id == Some(id) {
            return;
        }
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
        let words = node.story_text().split_whitespace().count();
        let minutes = words.div_ceil(180);
        (words, minutes)
    }
}
