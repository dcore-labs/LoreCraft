use crate::app::{LoreCraftApp, Screen};
use crate::canvas;
use crate::fonts::{self, AppFont};
use crate::graph::NodeKind;
use crate::i18n::{load_prefs, save_prefs, Lang, t};
use crate::templates;
use crate::theme;

use crate::welcome;
use eframe::egui;
use std::time::Duration;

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
                if ui.add_enabled(app.has_open_project, egui::Button::new(t(app.lang, "file.export"))).clicked() {
                    if let Some(res) = crate::export::export_project_dialog(&app.project) {
                        match res {
                            Ok(name) => app.status_msg = format!("{}: {}", t(app.lang, "file.exported"), name),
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
                if ui.button(crate::i18n::t(app.lang, "preferences...")).clicked() {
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

    // Preferences window
    if app.show_preferences {
        let mut open = app.show_preferences;
        egui::Window::new(crate::i18n::t(app.lang, "prefs.title"))
            .id(egui::Id::new("preferences_window"))
            .collapsible(false)
            .resizable(false)
            .fixed_size(egui::vec2(300.0, 200.0))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(crate::i18n::t(app.lang, "prefs.appearance"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::t(app.lang, "prefs.lang"));
                    if ui.selectable_label(app.lang == Lang::En, "English").clicked() {
                        app.lang = Lang::En;
                        let mut prefs = load_prefs();
                        prefs.lang = Lang::En;
                        save_prefs(&prefs);
                    }
                    if ui.selectable_label(app.lang == Lang::Ru, "Русский").clicked() {
                        app.lang = Lang::Ru;
                        let mut prefs = load_prefs();
                        prefs.lang = Lang::Ru;
                        save_prefs(&prefs);
                    }
                });
                ui.separator();
                ui.label(crate::i18n::t(app.lang, "prefs.font"));
                if ui.button(crate::i18n::t(app.lang, "font.jetbrains_mono")).clicked() {
                    app.current_font = AppFont::JetBrainsMono;
                    fonts::apply_font(ctx, app.current_font);
                    let mut prefs = load_prefs();
                    prefs.font = AppFont::JetBrainsMono;
                    save_prefs(&prefs);
                    app.current_font = AppFont::JetBrainsMono;
                }
                if ui.button(crate::i18n::t(app.lang, "font.pt_mono")).clicked() {
                    app.current_font = AppFont::PtMono;
                    fonts::apply_font(ctx, app.current_font);
                    let mut prefs = load_prefs();
                    prefs.font = AppFont::PtMono;
                    save_prefs(&prefs);
                    app.current_font = AppFont::PtMono;
                }
                if ui.button(crate::i18n::t(app.lang, "font.courier_prime")).clicked() {
                    app.current_font = AppFont::CourierPrime;
                    fonts::apply_font(ctx, app.current_font);
                    let mut prefs = load_prefs();
                    prefs.font = AppFont::CourierPrime;
                    save_prefs(&prefs);
                    app.current_font = AppFont::CourierPrime;
                }
            });
                app.show_preferences = open;
    }

    egui::TopBottomPanel::top("tabs_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let home_sel = app.screen == Screen::Welcome;
            if ui.selectable_label(home_sel, crate::i18n::t(app.lang, "tab.home")).clicked() && app.screen != Screen::Welcome {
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
                render_properties(app, ui);
            });
    }

    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(crate::i18n::t(app.lang, "status.bar"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.screen == Screen::Editor {
                    let zoom = (app.project.zoom * 100.0) as i32;
                    ui.label(format!("{}%", zoom));
                    ui.label(format!("{} {}", crate::i18n::t(app.lang, "status.nodes"), app.project.nodes.len()));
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
                    crate::focus::FocusOutput { exit, toggle_sprint, insert_skeleton } => {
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
                let _ = block_sprint_keys(app, ctx);
                if ctx.input(|i| i.key_pressed(egui::Key::F11)) {
                    app.focus_mode = !app.focus_mode;
                }
                canvas::show(ui, &mut app.project, &mut app.canvas, &mut app.active_id, app.lang);
            }
        }
    });

    if app.screen == Screen::Editor && app.playtest.open {
    if let Some(jump_id) = crate::playtest::show(ctx, &app.project, &mut app.playtest, app.lang) {
        app.select_and_center(jump_id);
    }
}

if let Some(action) = app.pending_action.clone() {
        egui::Window::new("Unsaved Changes")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(crate::i18n::t(app.lang, "modal.unsaved_body"));
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::t(app.lang, "modal.save")).clicked() {
                        if app.save_current_project() {
                            app.pending_action = None;
                            let action_to_apply = action.clone();
                            app.apply_pending(action_to_apply, ctx);
                        }
                    }
                    ui.add_space(8.0);
                    if ui.button(crate::i18n::t(app.lang, "modal.dont_save")).clicked() {
                        app.pending_action = None;
                        let action_to_apply = action.clone();
                        app.apply_pending(action_to_apply, ctx);
                    }
                    ui.add_space(8.0);
                    if ui.button(crate::i18n::t(app.lang, "modal.cancel")).clicked() {
                        app.pending_action = None;
                    }
                });
            });
    }
}

fn block_sprint_keys(app: &mut LoreCraftApp, ctx: &egui::Context) -> bool {
    let active = app.sprint.is_active();
    if active {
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
    active
}

fn render_properties(app: &mut LoreCraftApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    if app.screen != Screen::Editor {
        ui.heading(crate::i18n::t(app.lang, "props.title"));
        ui.separator();
        ui.label(if app.lang == crate::i18n::Lang::En { "No document open" } else { "Нет открытого документа" });
        ui.label(
            egui::RichText::new(if app.lang == crate::i18n::Lang::En { "Create or open .lorecraft" } else { "Создайте или откройте .lorecraft" })
                .small()
                .weak(),
        );
        return;
    }
    ui.heading(crate::i18n::t(app.lang, "props.title"));
    ui.separator();
    let active_id = app.active_id;
    if let Some(id) = active_id {
        if let Some(node) = app.project.node_mut(id) {
            ui.label(crate::i18n::t(app.lang, "props.type"));
            egui::ComboBox::from_id_salt(("inspector_kind", id))
                .selected_text(node.kind.clone().label(app.lang))
                .show_ui(ui, |ui| {
                    for kind in NodeKind::ALL {
                        ui.selectable_value(&mut node.kind, kind.clone(), kind.label(app.lang));
                    }
                });
            ui.label(crate::i18n::t(app.lang, "props.name"));
            ui.text_edit_singleline(&mut node.title);
        }
    }
    let (words, minutes) = app.word_count_and_read_time();
    ui.label(format!("{}: {}  |  {}: ~{} {}", crate::i18n::t(app.lang, "props.words"), words, crate::i18n::t(app.lang, "props.read"), minutes, crate::i18n::t(app.lang, "props.min")));
    ui.add_space(6.0);
    if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(crate::i18n::t(app.lang, "props.playtest"))).clicked() {
        let id = app.active_id.or_else(|| app.project.nodes.first().map(|n| n.id));
        if let Some(id) = id {
            app.playtest.start(id);
        }
    }
    ui.add_space(4.0);
    if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(crate::i18n::t(app.lang, "props.skeleton"))).clicked() {
        let lang = app.lang;
        if let Some(node) = app.active_node_mut() {
            let kind = node.kind.clone();
            templates::insert_skeleton_for(kind, &mut node.content, lang);
        }
    }
    ui.add_space(4.0);
    if app.sprint.is_active() {
        let (m, s) = app.sprint.remaining_mm_ss();
        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(format!("{} ({:02}:{:02})", crate::i18n::t(app.lang, "props.sprint_stop"), m, s))).clicked() {
            app.sprint.stop();
        }
        ui.colored_label(theme::ACCENT, crate::i18n::t(app.lang, "props.sprint_lock"));
    } else if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(crate::i18n::t(app.lang, "props.sprint_start"))).clicked() {
        app.sprint.start();
    }
    if app.project.nodes.len() > 1 {
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(crate::i18n::t(app.lang, "props.delete"))).clicked() {
            app.delete_active_node();
        }
    }
}
