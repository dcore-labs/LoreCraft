use crate::fonts::{self, AppFont};
use crate::storage::{self, LoreCraftProject, NoteCard};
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
    pub active_index: usize,
    pub sprint: SprintTimer,
    pub status_msg: String,
    pub current_font: AppFont,
    pub mascot_texture: Option<egui::TextureHandle>,
}

impl Default for LoreCraftApp {
    fn default() -> Self {
        Self {
            screen: Screen::Welcome,
            project: LoreCraftProject::new_empty("Новый мир"),
            project_path: None,
            recent_files: storage::load_recent(),
            active_index: 0,
            sprint: SprintTimer::default(),
            status_msg: "Готово".to_string(),
            current_font: AppFont::JetBrainsMono,
            mascot_texture: None,
        }
    }
}

impl LoreCraftApp {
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
            self.active_index = 0;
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
                self.active_index = 0;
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

    pub fn active_card_mut(&mut self) -> Option<&mut NoteCard> {
        self.project.cards.get_mut(self.active_index)
    }

    pub fn add_card(&mut self) {
        let num = self.project.cards.len() + 1;
        self.project.cards.push(NoteCard {
            title: format!("Новая карточка {}", num),
            content: String::new(),
        });
        self.active_index = self.project.cards.len() - 1;
        self.save_current_project();
    }

    pub fn cycle_font(&mut self, ctx: &egui::Context) {
        self.current_font = self.current_font.next();
        fonts::apply_font(ctx, self.current_font);
        self.status_msg = format!("Шрифт: {}", self.current_font.label());
    }

    pub fn word_count_and_read_time(&self) -> (usize, usize) {
        let Some(card) = self.project.cards.get(self.active_index) else {
            return (0, 0);
        };
        let words = card.content.split_whitespace().count();
        let minutes = if words == 0 { 0 } else { (words + 179) / 180 };
        (words, minutes)
    }
}
