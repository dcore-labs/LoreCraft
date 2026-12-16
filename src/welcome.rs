use crate::app::{LoreCraftApp, Preset};
use crate::i18n::t;
use crate::theme;
use eframe::egui;
use std::path::PathBuf;

pub fn show(app: &mut LoreCraftApp, ui: &mut egui::Ui) {
    if app.mascot_texture.is_none() {
        app.mascot_texture = crate::theme::load_mascot_texture(ui.ctx());
    }
    let mut create_clicked = false;
    let mut open_clicked = false;
    let mut open_recent: Option<PathBuf> = None;
    let mut preset_clicked: Option<Preset> = None;

    ui.vertical_centered(|ui| {
        ui.add_space(20.0);
        if let Some(tex) = &app.mascot_texture {
            ui.add(
                egui::Image::new(tex)
                    .max_size(egui::vec2(80.0, 80.0))
                    .corner_radius(14.0),
            );
            ui.add_space(8.0);
        }
        ui.heading(egui::RichText::new(t(app.lang, "welcome.title")).size(22.0));
        ui.label(t(app.lang, "welcome.subtitle"));
        ui.add_space(12.0);

        let main_width = 640.0_f32.min(ui.available_width());
        let main_height = ui.available_height();
        ui.allocate_ui_with_layout(
            egui::vec2(main_width, main_height),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.vertical(|ui| {
                    // Центрирование кнопок "Новый файл" и "Открыть"
                    ui.horizontal(|ui| {
                        ui.add_space(((ui.available_width() - 260.0) * 0.5).max(0.0));
                        let create_btn = egui::Button::new(
                            egui::RichText::new(t(app.lang, "welcome.new"))
                                .color(egui::Color32::WHITE),
                        )
                        .fill(theme::ACCENT)
                        .min_size(egui::vec2(150.0, 34.0));
                        if ui.add(create_btn).clicked() {
                            create_clicked = true;
                        }
                        let open_btn = egui::Button::new(t(app.lang, "welcome.open"))
                            .min_size(egui::vec2(150.0, 34.0));
                        if ui.add(open_btn).clicked() {
                            open_clicked = true;
                        }
                    });

                    if !app.recent_files.is_empty() {
                        ui.add_space(16.0);
                        ui.label(egui::RichText::new(t(app.lang, "welcome.recent")).strong());
                        ui.add_space(4.0);
                        for path in app.recent_files.clone() {
                            let name = path
                                .file_name()
                                .and_then(|s| s.to_str())
                                .unwrap_or("project.lorecraft")
                                .to_string();
                            if ui.button(&name).clicked() {
                                open_recent = Some(path.clone());
                            }
                            ui.label(
                                egui::RichText::new(path.display().to_string())
                                    .small()
                                    .weak(),
                            );
                            ui.add_space(6.0);
                        }
                    }

                    ui.add_space(16.0);
                    ui.label(egui::RichText::new(t(app.lang, "welcome.quickstart")).strong());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        let presets = [
                            (Preset::Scene, t(app.lang, "node.scene")),
                            (Preset::QuestBranch, t(app.lang, "node.scene")),
                            (Preset::Dialogue, t(app.lang, "node.dialogue")),
                            (Preset::LoreWorld, t(app.lang, "node.lore")),
                        ];
                        for (preset, label) in presets {
                            egui::Frame::group(ui.style()).show(ui, |ui| {
                                let btn = egui::Button::new(format!(
                                    "{}\n{}",
                                    label,
                                    t(app.lang, "welcome.template")
                                ))
                                .fill(theme::PANEL_BG)
                                .min_size(egui::vec2(130.0, 52.0));
                                if ui.add(btn).clicked() {
                                    preset_clicked = Some(preset);
                                }
                            });
                        }
                    });

                    ui.add_space(16.0);
                    // Центрирование нижних плашек подсказок
                    ui.allocate_ui_with_layout(
                        egui::vec2(ui.available_width(), 0.0),
                        egui::Layout::top_down(egui::Align::Center),
                        |ui| {
                            ui.horizontal(|ui| {
                                ui.add_space(((ui.available_width() - 560.0) * 0.5).max(0.0));
                                for (title, text) in [
                                    (
                                        t(app.lang, "props.skeleton"),
                                        t(app.lang, "welcome.feat_skel"),
                                    ),
                                    (
                                        t(app.lang, "props.sprint_start"),
                                        t(app.lang, "welcome.feat_sprint"),
                                    ),
                                    (
                                        t(app.lang, "welcome.feat_nav"),
                                        t(app.lang, "welcome.feat_nav_desc"),
                                    ),
                                ] {
                                    egui::Frame::group(ui.style()).show(ui, |ui| {
                                        ui.set_min_width(110.0);
                                        ui.label(egui::RichText::new(title).strong());
                                        ui.label(egui::RichText::new(text).small().weak());
                                    });
                                }
                            });
                        },
                    );
                });
            },
        );
    });

    if create_clicked {
        app.request_new_project();
    } else if open_clicked {
        app.request_open_dialog();
    } else if let Some(path) = open_recent {
        app.request_open_path(path);
    } else if let Some(preset) = preset_clicked {
        app.request_preset(preset);
    }
}
