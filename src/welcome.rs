use crate::app::LoreCraftApp;
use crate::theme;
use eframe::egui;
use std::path::PathBuf;

pub fn show(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if app.mascot_texture.is_none() {
        app.mascot_texture = theme::load_mascot_texture(ctx);
    }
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
