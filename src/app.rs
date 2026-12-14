use crate::fonts::{self, AppFont};
use crate::storage;
use crate::timer::SprintTimer;
use eframe::egui;

pub struct NoteCard {
    pub title: String,
    pub content: String,
    pub ext: String,
    pub filename: String,
}

impl NoteCard {
    pub fn new(title: &str, ext: &str) -> Self {
        let filename = format!("{}.{}", storage::sanitize_filename(title), ext);
        Self {
            title: title.to_string(),
            content: String::new(),
            ext: ext.to_string(),
            filename,
        }
    }
}

pub struct LoreCraftApp {
    pub cards: Vec<NoteCard>,
    pub active_index: usize,
    pub sprint: SprintTimer,
    pub status_msg: String,
    pub current_font: AppFont,
}

impl Default for LoreCraftApp {
    fn default() -> Self {
        Self {
            cards: storage::load_cards(),
            active_index: 0,
            sprint: SprintTimer::default(),
            status_msg: "Готово".to_string(),
            current_font: AppFont::JetBrainsMono,
        }
    }
}

impl LoreCraftApp {
    pub fn active_card_mut(&mut self) -> Option<&mut NoteCard> {
        self.cards.get_mut(self.active_index)
    }

    pub fn add_card(&mut self) {
        self.save_active_card();
        let num = self.cards.len() + 1;
        let mut card = NoteCard::new(&format!("Новая карточка {}", num), "md");
        let _ = storage::save_card(&mut card);
        self.cards.push(card);
        self.active_index = self.cards.len() - 1;
        self.status_msg = "Создана новая карточка".to_string();
    }

    pub fn save_active_card(&mut self) {
        if let Some(card) = self.cards.get_mut(self.active_index) {
            match storage::save_card(card) {
                Ok(()) => self.status_msg = format!("Сохранено: {}", card.filename),
                Err(err) => self.status_msg = err,
            }
        }
    }

    pub fn set_active_ext(&mut self, ext: &str) {
        if let Some(card) = self.cards.get_mut(self.active_index) {
            card.ext = ext.to_string();
        }
        self.save_active_card();
    }

    pub fn cycle_font(&mut self, ctx: &egui::Context) {
        self.current_font = self.current_font.next();
        fonts::apply_font(ctx, self.current_font);
        self.status_msg = format!("Шрифт: {}", self.current_font.label());
    }

    pub fn word_count_and_read_time(&self) -> (usize, usize) {
        let Some(card) = self.cards.get(self.active_index) else {
            return (0, 0);
        };
        let words = card.content.split_whitespace().count();
        let minutes = if words == 0 { 0 } else { (words + 179) / 180 };
        (words, minutes)
    }
}
