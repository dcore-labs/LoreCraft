use crate::app::{LoreCraftApp, Screen};
use crate::templates;
use crate::theme;
use eframe::egui;
use std::path::PathBuf;
use std::time::Duration;

pub fn render(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if app.mascot_texture.is_none() {
        app.mascot_texture = theme::load_mascot_texture(ctx);
    }

    match app.screen {
        Screen::Welcome => render_welcome(app, ctx),
        Screen::Editor => render_editor(app, ctx),
    }
}

fn render_welcome(app: &mut LoreCraftApp, ctx: &egui::Context) {
    let mut create_clicked = false;
    let mut open_clicked = false;
    let mut open_recent: Option<PathBuf> = None;

    egui::CentralPanel::default().show(ctx, |ui| {
        ui.vertical_centered(|ui| {
            ui.add_space(48.0);
            if let Some(tex) = &app.mascot_texture {
                ui.add(egui::Image::new(tex).max_size(egui::vec2(140.0, 140.0)));
                ui.add_space(12.0);
            }
            ui.heading(egui::RichText::new("LoreCraft").size(30.0));
            ui.label("Мастерская сценариев, квестов и лора");
            ui.add_space(28.0);

            let create_btn = egui::Button::new(
                egui::RichText::new("+ Создать проект (.lorecraft)").color(egui::Color32::WHITE),
            )
            .fill(theme::ACCENT)
            .min_size(egui::vec2(270.0, 38.0));

            if ui.add(create_btn).clicked() {
                create_clicked = true;
            }
            ui.add_space(8.0);

            let open_btn =
                egui::Button::new("Открыть проект (.lorecraft)").min_size(egui::vec2(270.0, 34.0));
            if ui.add(open_btn).clicked() {
                open_clicked = true;
            }

            if !app.recent_files.is_empty() {
                ui.add_space(28.0);
                ui.label(egui::RichText::new("Недавние проекты").strong());
                ui.add_space(6.0);
                for path in &app.recent_files {
                    let name = path
                        .file_name()
                        .and_then(|s| s.to_str())
                        .unwrap_or("project.lorecraft");
                    if ui.button(name).on_hover_text(path.display().to_string()).clicked() {
                        open_recent = Some(path.clone());
                    }
                }
            }
        });
    });

    if create_clicked {
        app.create_new_project();
    } else if open_clicked {
        app.open_project_dialog();
    } else if let Some(path) = open_recent {
        app.open_project_from_path(path);
    }
}

fn render_editor(app: &mut LoreCraftApp, ctx: &egui::Context) {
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
    let mut go_home = false;

    egui::SidePanel::left("cards_panel")
        .default_width(240.0)
        .show(ctx, |ui| {
            ui.add_space(6.0);
            if ui.button("← На главную").clicked() {
                go_home = true;
            }
            ui.add_space(6.0);
            ui.heading(&app.project.project_name);
            ui.add_space(6.0);
            if ui.button("+ Новая карточка").clicked() {
                should_add = true;
            }
            ui.separator();

            egui::ScrollArea::vertical().show(ui, |ui| {
                for (i, card) in app.project.cards.iter().enumerate() {
                    let is_selected = i == app.active_index;
                    if ui.selectable_label(is_selected, &card.title).clicked() {
                        selected = i;
                    }
                }
            });
        });

    if go_home {
        app.back_to_welcome();
        return;
    }

    if selected != app.active_index {
        app.save_current_project();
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
                ui.colored_label(theme::ACCENT, "Backspace и Delete отключены");
            } else if ui.button("Спринт 5 мин").clicked() {
                app.sprint.start();
            }
            if ui.button(format!("Шрифт: {}", app.current_font.label())).clicked() {
                app.cycle_font(ctx);
            }
        });
        ui.separator();

        if save_clicked {
            app.save_current_project();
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
