use crate::app::{LoreCraftApp, Screen};
use crate::canvas;
use crate::i18n::t;
use crate::templates;
use crate::theme;

use crate::welcome;
use eframe::egui;

pub fn render(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if ctx.input(|i| i.viewport().close_requested()) && app.is_dirty() && !app.allow_close {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        app.pending_action = Some(crate::app::PendingAction::ExitApp);
    }

    if app.screen == Screen::Editor
        && ctx.input(|i| i.key_pressed(egui::Key::S) && i.modifiers.ctrl)
    {
        app.save_current_project();
    }

    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.menu_button(t(app.lang, "menu.file"), |ui| {
                if ui.button(t(app.lang, "project.new")).clicked() {
                    app.request_new_project();
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "file.open")).clicked() {
                    app.request_open_dialog();
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "file.save")).clicked() {
                    app.save_current_project();
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "file.close")).clicked() {
                    app.request_close_project();
                    ui.close_menu();
                }
                if ui
                    .add_enabled(
                        app.has_open_project,
                        egui::Button::new(t(app.lang, "file.export")),
                    )
                    .clicked()
                {
                    if let Some(res) = crate::export::export_project_dialog(&app.project) {
                        match res {
                            Ok(name) => {
                                app.status_msg =
                                    format!("{}: {}", t(app.lang, "file.exported"), name)
                            }
                            Err(err) => app.status_msg = err,
                        }
                    }
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "file.exit")).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(t(app.lang, "menu.edit"), |ui| {
                if ui
                    .button(crate::i18n::t(app.lang, "preferences..."))
                    .clicked()
                {
                    app.show_preferences = !app.show_preferences;
                    ui.close_menu();
                }
            });
            ui.menu_button(crate::i18n::t(app.lang, "menu.view"), |ui| {
                if ui.button(t(app.lang, "view.reset_camera")).clicked() {
                    app.center_active();
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "view.toggle_font")).clicked() {
                    app.cycle_font(ctx);
                    ui.close_menu();
                }
                if ui.button(crate::i18n::t(app.lang, "menu.focus")).clicked() {
                    app.focus_mode = !app.focus_mode;
                    ui.close_menu();
                }
            });
            ui.menu_button(crate::i18n::t(app.lang, "menu.help"), |ui| {
                ui.label(crate::i18n::t(app.lang, "help.pan"));
                ui.label(crate::i18n::t(app.lang, "help.zoom"));
                ui.label(crate::i18n::t(app.lang, "help.save"));
                ui.label(crate::i18n::t(app.lang, "help.esc"));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn = egui::Button::new(crate::i18n::t(app.lang, "menu.community"))
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT));
                if ui.add(btn).clicked() {
                    app.status_msg = crate::i18n::t(app.lang, "status.community_soon").to_string();
                }
            });
        });
    });

    crate::properties_ui::render_preferences(app, ctx);

    egui::TopBottomPanel::top("tabs_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let home_sel = app.screen == Screen::Welcome;
            if ui
                .selectable_label(home_sel, crate::i18n::t(app.lang, "tab.home"))
                .clicked()
                && app.screen != Screen::Welcome
            {
                app.back_to_welcome();
            }
            if app.has_open_project {
                let name = app
                    .project_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or(crate::i18n::t(app.lang, "tab.untitled"));
                let _tab_id = "project_tab";
                let is_selected = app.screen == Screen::Editor;
                let tab_name = if app.is_dirty() {
                    format!("{}*", name)
                } else {
                    name.to_string()
                };
                if ui.selectable_label(is_selected, tab_name).clicked() {
                    app.screen = Screen::Editor;
                }
                if ui.small_button("×").clicked() {
                    app.request_close_project();
                }
            }
        });
    });

    // Tree panel: only show in Editor mode, not in focus_mode
    if app.screen == Screen::Editor && !app.focus_mode {
        egui::SidePanel::left("tree_panel")
            .default_width(250.0)
            .width_range(200.0..=300.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                if ui.button(crate::i18n::t(app.lang, "tree.add")).clicked() {
                    // TODO: add node logic
                }
                crate::tree::show(ui, &app.project, app.active_id, app.lang);
            });
    }

    // Properties panel: show except when in Editor + focus_mode
    if !(app.screen == Screen::Editor && app.focus_mode) {
        egui::SidePanel::right("properties_panel")
            .default_width(250.0)
            .width_range(220.0..=320.0)
            .show(ctx, |ui| {
                crate::properties_ui::render_properties(app, ui);
            });
    }

    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t(app.lang, "status.bar"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.screen == Screen::Editor {
                    let zoom = (app.project.zoom * 100.0) as i32;
                    ui.label(format!("{}%", zoom));
                    ui.label(format!(
                        "{} {}",
                        crate::i18n::t(app.lang, "status.nodes"),
                        app.project.nodes.len()
                    ));
                }
                ui.label(app.status_msg.clone());
            });
        });
    });

    egui::CentralPanel::default().show(ctx, |ui| {
        if app.screen == Screen::Editor && app.focus_mode {
            let (words, minutes) = app.word_count_and_read_time();
            let lang = app.lang;
            if let Some(node) = app.active_id.and_then(|id| app.project.node_mut(id)) {
                let output = crate::focus::show(ui, node, lang, &mut app.sprint, words, minutes);
                match output {
                    crate::focus::FocusOutput {
                        exit,
                        toggle_sprint,
                        insert_skeleton,
                    } => {
                        if exit {
                            app.focus_mode = false;
                        }
                        if toggle_sprint {
                            if app.sprint.is_active() {
                                app.sprint.stop();
                            } else {
                                app.sprint.start();
                            }
                        }
                        if insert_skeleton {
                            let lang = app.lang;
                            if let Some(node) = app.active_node_mut() {
                                let kind = node.kind.clone();
                                templates::insert_skeleton_for(kind, &mut node.content, lang);
                            }
                        }
                    }
                }
            } else {
                app.focus_mode = false;
            }
        }
        match app.screen {
            Screen::Welcome => welcome::show(app, ui),
            Screen::Editor => {
                let _ = crate::properties_ui::block_sprint_keys(app, ctx);
                if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
                    app.focus_mode = !app.focus_mode;
                }
                canvas::show(
                    ui,
                    &mut app.project,
                    &mut app.canvas,
                    &mut app.active_id,
                    app.lang,
                );
            }
        }
    });

    if app.screen == Screen::Editor && app.playtest.open {
        if let Some(jump_id) = crate::playtest::show(ctx, &app.project, &mut app.playtest, app.lang)
        {
            app.select_and_center(jump_id);
        }
    }

    crate::properties_ui::render_pending_action(app, ctx);
}
