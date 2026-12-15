use crate::graph::GraphNode;
use crate::i18n::Lang;
use crate::theme;
use crate::timer::SprintTimer;
use eframe::egui;

#[derive(Default)]
pub struct FocusOutput {
    pub exit: bool,
    pub toggle_sprint: bool,
    pub insert_skeleton: bool,
}

pub fn show(
    ui: &mut egui::Ui,
    node: &mut GraphNode,
    lang: Lang,
    sprint: &mut SprintTimer,
    words: usize,
    minutes: usize,
) -> FocusOutput {
    let mut out = FocusOutput::default();

    // Центрированная колонка
    let available_height = ui.available_height();
    let total_margin = 32.0; // 16.0 * 2
    let max_width = (ui.available_width() - total_margin).min(740.0);
    let width = max_width.max(600.0);

    ui.add_space(total_margin);
    ui.vertical_centered(|ui| {
        ui.allocate_ui(egui::vec2(width, available_height), |ui| {
            // Шапка
            egui::Grid::new("focus_header").show(ui, |ui| {
                ui.label(egui::RichText::new(node.kind.clone().label(lang)).color(node.kind.clone().color()));
                ui.label(egui::RichText::new(&node.title).strong());
                ui.label(egui::RichText::new("Каркас").strong());
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    if ui.button("Каркас").clicked() {
                        out.insert_skeleton = true;
                    }
                });
                ui.label(egui::RichText::new("Спринт").strong());
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    let _ = ui.selectable_label(sprint.is_active(), "5 мин");
                });
                ui.label(egui::RichText::new("Выйти [F11]").strong());
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    if ui.button("Стоп").clicked() {
                        out.toggle_sprint = true;
                    }
                });
            });

            // Статистика
            ui.add_space(4.0);
            let sprint_status = if sprint.is_active() {
                egui::RichText::new("Backspace и Delete отключены").color(theme::ACCENT)
            } else {
                egui::RichText::new(format!("Слов: {}  |  Чтение: ~{} мин", words, minutes))
            };
            ui.label(sprint_status);

            // Редактор
            ui.add_space(4.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut node.content)
                        .desired_width(f32::INFINITY)
                        .desired_rows(24)
                        .frame(false)
                        .hint_text_font(egui::FontId::monospace(14.0)),
                );
            });
        });
    });
    ui.add_space(total_margin);
    out
}
