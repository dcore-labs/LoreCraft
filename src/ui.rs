use crate::app::LoreCraftApp;
use crate::storage::SUPPORTED_EXTS;
use crate::templates;
use eframe::egui;
use std::time::Duration;

pub fn render(app: &mut LoreCraftApp, ctx: &egui::Context) {
    let sprint_active = app.sprint.is_active();
    if sprint_active {
        ctx.request_repaint_after(Duration::from_millis(250));
        ctx.input_mut(|i| {
            i.events.retain(|event| {
                !matches!(
                    event,
                    egui::Event::Key {
                        key: egui::Key::Backspace | egui::Key::Delete,
                        ..
                    }
                )
            });
        });
    }

    let mut selected = app.active_index;
    let mut should_add = false;

    egui::SidePanel::left("cards_panel")
        .default_width(240.0)
        .show(ctx, |ui| {
            ui.add_space(6.0);
            ui.heading("LoreCraft");
            ui.add_space(6.0);
            if ui.button("+ Новая карточка").clicked() {
                should_add = true;
            }
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, card) in app.cards.iter().enumerate() {
                    let is_selected = i == app.active_index;
                    let label = format!("{} (.{})", card.title, card.ext);
                    if ui.selectable_label(is_selected, label).clicked() {
                        selected = i;
                    }
                }
            });
        });

    if selected != app.active_index {
        app.save_active_card();
        app.active_index = selected;
    }
    if should_add {
        app.add_card();
    }

    let (words, minutes) = app.word_count_and_read_time();

    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!(
                "Слов: {}  |  Чтение: ~{} мин  |  {}",
                words, minutes, app.status_msg
            ));
        });
    });

    egui::CentralPanel::default().show(ctx, |ui| {
        let mut insert_template = false;
        let mut save_clicked = false;
        let mut new_ext: Option<&str> = None;
        let current_ext = app
            .cards
            .get(app.active_index)
            .map(|c| c.ext.as_str())
            .unwrap_or("md")
            .to_string();

        ui.horizontal(|ui| {
            if ui.button("Сохранить").clicked() {
                save_clicked = true;
            }
            if ui.button("Каркас").clicked() {
                insert_template = true;
            }
            if sprint_active {
                let (m, s) = app.sprint.remaining_mm_ss();
                if ui.button(format!("Стоп спринт ({:02}:{:02})", m, s)).clicked() {
                    app.sprint.stop();
                }
                ui.colored_label(
                    egui::Color32::from_rgb(94, 198, 212),
                    "Backspace и Delete отключены",
                );
            } else if ui.button("Спринт 5 мин").clicked() {
                app.sprint.start();
            }
            if ui.button(format!("Шрифт: {}", app.current_font.label())).clicked() {
                app.cycle_font(ctx);
            }

            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for &ext in SUPPORTED_EXTS.iter().rev() {
                    let is_active = current_ext == ext;
                    if ui.selectable_label(is_active, format!(".{}", ext)).clicked() {
                        new_ext = Some(ext);
                    }
                }
            });
        });
        ui.separator();

        if save_clicked {
            app.save_active_card();
        }
        if let Some(ext) = new_ext {
            app.set_active_ext(ext);
        }

        if let Some(card) = app.active_card_mut() {
            if insert_template {
                templates::insert_skeleton(&mut card.content);
            }
            ui.add(
                egui::TextEdit::singleline(&mut card.title)
                    .font(egui::TextStyle::Heading)
                    .desired_width(f32::INFINITY)
                    .frame(false),
            );
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                ui.add(
                    egui::TextEdit::multiline(&mut card.content)
                        .hint_text("Начни писать сцену, квест или диалог...")
                        .desired_width(f32::INFINITY)
                        .desired_rows(25)
                        .frame(false),
                );
            });
        }
    });
}
