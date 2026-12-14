use eframe::egui;

/// Модуль редактора текста с подсчётом слов
pub struct TextEditor {
    left_text: String,
    right_text: String,
}

impl TextEditor {
    pub fn new() -> Self {
        Self {
            left_text: String::new(),
            right_text: String::new(),
        }
    }

    pub fn word_count(&self, text: &str) -> usize {
        text.split_whitespace().count()
    }

    pub fn update(&mut self, ui: &mut egui::Ui) {
        // Левая панель
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(30, 32, 34))
                .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                .show(ui, |ui| {
                    ui.label("Левая панель:");
                    ui.separator();
                    egui::TextEdit::multiline(&mut self.left_text)
                        .text_font(egui::FontId::monospaced(14.0))
                        .desired_width(300.0)
                        .show(ui).inner
                });
            
            // Счётчик слов для левой панели
            ui.label(format!("Слов: {}", self.word_count(&self.left_text)));
        });

        // Правая панель
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Frame::none()
                .fill(egui::Color32::from_rgb(30, 32, 34))
                .inner_margin(egui::Margin::symmetric(10.0, 10.0))
                .show(ui, |ui| {
                    ui.label("Правая панель:");
                    ui.separator();
                    egui::TextEdit::multiline(&mut self.right_text)
                        .text_font(egui::FontId::monospaced(14.0))
                        .desired_width(300.0)
                        .show(ui).inner
                });
            
            // Счётчик слов для правой панели
            ui.label(format!("Слов: {}", self.word_count(&self.right_text)));
        });
    }
}
