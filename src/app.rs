use crate::canvas::CanvasState;
use crate::fonts::{self, AppFont};
use crate::graph::{GraphNode, LoreCraftProject};
use crate::storage;
use crate::timer::SprintTimer;
use eframe::egui;
use std::path::PathBuf;

#[derive(PartialEq, Eq)]
pub enum Screen {
    Welcome,
    Editor,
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
    pub mascot_texture: Option<egui::TextureHandle>,
}

impl Default for LoreCraftApp {
    fn default() -> Self {
        let project = LoreCraftProject::new_empty("Новый мир");
        let active_id = project.nodes.first().map(|n| n.id);
        Self {
            screen: Screen::Welcome,
            project,
            project_path: None,
            recent_files: storage::load_recent(),
            active_id,
            canvas: CanvasState::default(),
            sprint: SprintTimer::default(),
            status_msg: "Готово".to_string(),
            current_font: AppFont::JetBrainsMono,
            mascot_texture: None,
        }
    }
}

impl LoreCraftApp {
    fn activate_first_node(&mut self) {
        self.active_id = self.project.nodes.first().map(|n| n.id);
    }

    pub fn create_new_project(&mut self) {
        if let Some(path) = storage::pick_new_project_path() {
            let name = path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("Новый мир")
                .to_string();
            let project = LoreCraftProject::new_empty(&name);
            if let Err(err) = storage::save_project(&path, &project) {
                self.status_msg = err;
                return;
            }
            storage::add_recent(&path);
            self.recent_files = storage::load_recent();
            self.project = project;
            self.project_path = Some(path);
            self.canvas = CanvasState::default();
            self.activate_first_node();
            self.screen = Screen::Editor;
            self.status_msg = "Создан новый проект".to_string();
        }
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
                self.status_msg = "Проект открыт".to_string();
            }
            Err(err) => self.status_msg = err,
        }
    }

    pub fn save_current_project(&mut self) {
        let Some(path) = &self.project_path else {
            return;
        };
        match storage::save_project(path, &self.project) {
            Ok(()) => {
                let name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("проект.lorecraft");
                self.status_msg = format!("Сохранено: {}", name);
            }
            Err(err) => self.status_msg = err,
        }
    }

    pub fn back_to_welcome(&mut self) {
        self.save_current_project();
        self.sprint.stop();
        self.recent_files = storage::load_recent();
        self.screen = Screen::Welcome;
    }

    pub fn active_node(&self) -> Option<&GraphNode> {
        self.active_id.and_then(|id| self.project.node(id))
    }

    pub fn active_node_mut(&mut self) -> Option<&mut GraphNode> {
        let id = self.active_id?;
        self.project.node_mut(id)
    }

    /// Просит холст добавить узел в центр видимой области.
    pub fn add_node(&mut self) {
        self.canvas.pending_add = true;
    }

    /// Клик в дереве: активировать узел и отцентрировать на нём камеру.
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
