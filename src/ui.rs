use crate::app::{LoreCraftApp, Screen};
use crate::canvas;
use crate::fonts::{self, AppFont};
use crate::graph::NodeKind;
use crate::i18n::{load_prefs, save_prefs, Lang, tr};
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
            ui.menu_button(tr(app.lang, "File", "Файл"), |ui| {
                if ui.button(tr(app.lang, "New Project", "Новый проект")).clicked() {
                    app.request_new_project();
                    ui.close_menu();
                }
                if ui.button(tr(app.lang, "Open...", "Открыть...")).clicked() {
                    app.request_open_dialog();
                    ui.close_menu();
                }
                if ui.button(tr(app.lang, "Save [Ctrl+S]", "Сохранить [Ctrl+S]")).clicked() {
                    app.save_current_project();
                    ui.close_menu();
                }
                if ui.button(tr(app.lang, "Close Project", "Закрыть проект")).clicked() {
                    app.request_close_project();
                    ui.close_menu();
                }
                if ui.add_enabled(app.has_open_project, egui::Button::new(tr(app.lang, "Export...", "Экспорт..."))).clicked() {
                    if let Some(res) = crate::export::export_project_dialog(&app.project) {
                        match res {
                            Ok(name) => app.status_msg = format!("{}: {}", tr(app.lang, "Exported", "Экспортировано"), name),
                            Err(err) => app.status_msg = err,
                        }
                    }
                    ui.close_menu();
                }
                if ui.button(tr(app.lang, "Exit", "Выход")).clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button(tr(app.lang, "Edit", "Правка"), |ui| {
                if ui.button(tr(app.lang, "Preferences...", "Настройки...")).clicked() {
                    app.show_preferences = !app.show_preferences;
                    ui.close_menu();
                }
            });
            ui.menu_button(tr(app.lang, "View", "Вид"), |ui| {
                if ui.button(tr(app.lang, "Reset Camera 100%", "Сбросить камеру 100%")).clicked() {
                    app.center_active();
                    ui.close_menu();
                }
                if ui.button(tr(app.lang, "Toggle Font", "Переключить шрифт")).clicked() {
                    app.cycle_font(ctx);
                    ui.close_menu();
                }
                if ui.button(tr(app.lang, "Focus [F11]", "Фокус [F11]")).clicked() {
                    app.focus_mode = !app.focus_mode;
                    ui.close_menu();
                }
            });
            ui.menu_button(tr(app.lang, "Help", "Справка"), |ui| {
                ui.label(tr(app.lang, "Space + LMB: move canvas", "Пробел + ЛКМ: двигать холст"));
                ui.label(tr(app.lang, "Wheel: zoom", "Колёсико: зум"));
                ui.label(tr(app.lang, "Ctrl+S: save", "Ctrl+S: сохранить"));
                ui.label(tr(app.lang, "Esc: cancel drag", "Esc: отменить провод"));
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn = egui::Button::new("Сообщество")
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT));
                if ui.add(btn).clicked() {
                    app.status_msg = tr(app.lang, "Community link will appear later", "Ссылка на сообщество появится позже").to_string();
                }
            });
        });
    });

    // Preferences window
    if app.show_preferences {
        let mut open = app.show_preferences;
        egui::Window::new(tr(app.lang, "Preferences", "Настройки"))
            .id(egui::Id::new("preferences_window"))
            .collapsible(false)
            .resizable(false)
            .fixed_size(egui::vec2(300.0, 200.0))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(tr(app.lang, "Appearance", "Внешний вид"));
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(tr(app.lang, "Language", "Язык"));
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
                ui.label(tr(app.lang, "Font", "Шрифт"));
                if ui.button(tr(app.lang, "JetBrains Mono", "JetBrains Mono")).clicked() {
                    app.current_font = AppFont::JetBrainsMono;
                    fonts::apply_font(ctx, app.current_font);
                    let mut prefs = load_prefs();
                    prefs.font = AppFont::JetBrainsMono;
                    save_prefs(&prefs);
                    app.current_font = AppFont::JetBrainsMono;
                }
                if ui.button(tr(app.lang, "PT Mono", "PT Mono")).clicked() {
                    app.current_font = AppFont::PtMono;
                    fonts::apply_font(ctx, app.current_font);
                    let mut prefs = load_prefs();
                    prefs.font = AppFont::PtMono;
                    save_prefs(&prefs);
                    app.current_font = AppFont::PtMono;
                }
                if ui.button(tr(app.lang, "Courier Prime", "Courier Prime")).clicked() {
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
            if ui.selectable_label(home_sel, tr(app.lang, "Home", "Главная")).clicked() && app.screen != Screen::Welcome {
                app.back_to_welcome();
            }
            if app.has_open_project {
                let name = app
                    .project_path
                    .as_ref()
                    .and_then(|p| p.file_name())
                    .and_then(|s| s.to_str())
                    .unwrap_or("Без имени");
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
                if ui.button(tr(app.lang, "Add Node", "Добавить узел")).clicked() {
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
            ui.label(tr(app.lang, "Space + LMB: move canvas  | Wheel: zoom  | Ctrl+S: save", "Пробел + ЛКМ: двигать холст  |  Колёсико: зум  |  Ctrl+S: сохранить"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if app.screen == Screen::Editor {
                    let zoom = (app.project.zoom * 100.0) as i32;
                    ui.label(format!("{}%", zoom));
                    ui.label(format!("Узлов: {}", app.project.nodes.len()));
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
    if let Some(jump_id) = crate::playtest::show(ctx, &app.project, &mut app.playtest) {
        app.select_and_center(jump_id);
    }
}

if let Some(action) = app.pending_action.clone() {
        egui::Window::new("Unsaved Changes")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(tr(app.lang, "Unsaved changes. Save before closing?", "В проекте есть несохранённые изменения. Сохранить перед закрытием?"));
                ui.horizontal(|ui| {
                    if ui.button(tr(app.lang, "Save", "Сохранить")).clicked() {
                        if app.save_current_project() {
                            app.pending_action = None;
                            let action_to_apply = action.clone();
                            app.apply_pending(action_to_apply, ctx);
                        }
                    }
                    ui.add_space(8.0);
                    if ui.button(tr(app.lang, "Don't Save", "Не сохранять")).clicked() {
                        app.pending_action = None;
                        let action_to_apply = action.clone();
                        app.apply_pending(action_to_apply, ctx);
                    }
                    ui.add_space(8.0);
                    if ui.button(tr(app.lang, "Cancel", "Отмена")).clicked() {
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
        ui.heading(tr(app.lang, "Properties", "Свойства"));
        ui.separator();
        ui.label(tr(app.lang, "No document open", "Нет открытого документа"));
        ui.label(
            egui::RichText::new("Создайте или откройте .lorecraft")
                .small()
                .weak(),
        );
        return;
    }
    ui.heading(tr(app.lang, "Node Properties", "Свойства узла"));
    ui.separator();
    let active_id = app.active_id;
    if let Some(id) = active_id {
        if let Some(node) = app.project.node_mut(id) {
            ui.label(tr(app.lang, "Type", "Тип"));
            egui::ComboBox::from_id_salt(("inspector_kind", id))
                .selected_text(node.kind.clone().label(app.lang))
                .show_ui(ui, |ui| {
                    for kind in NodeKind::ALL {
                        ui.selectable_value(&mut node.kind, kind.clone(), kind.label(app.lang));
                    }
                });
            ui.label(tr(app.lang, "Title", "Заголовок"));
            ui.text_edit_singleline(&mut node.title);
        }
    }
    let (words, minutes) = app.word_count_and_read_time();
    ui.label(format!("{}: {}  |  {}: ~{} мин", tr(app.lang, "Words", "Слов"), words, tr(app.lang, "Reading time", "Чтение"), minutes));
    ui.add_space(8.0);
        if ui.button(tr(app.lang, "Playtest", "Плейтест")).clicked() {
            let id = app.active_id.or_else(|| app.project.nodes.first().map(|n| n.id));
            if let Some(id) = id {
                app.playtest.start(id);
            }
        }
    if ui.button(tr(app.lang, "Skeleton", "Каркас")).clicked() {
        let lang = app.lang;
        if let Some(node) = app.active_node_mut() {
            let kind = node.kind.clone();
            templates::insert_skeleton_for(kind, &mut node.content, lang);
        }
    }
    if app.sprint.is_active() {
        let (m, s) = app.sprint.remaining_mm_ss();
        if ui.button(format!("{} ({:02}:{:02})", tr(app.lang, "Stop Sprint", "Стоп спринт"), m, s)).clicked() {
            app.sprint.stop();
        }
        ui.colored_label(theme::ACCENT, tr(app.lang, "Backspace and Delete disabled", "Backspace и Delete отключены"));
    } else if ui.button(format!("{} 5 min", tr(app.lang, "Start Sprint", "Спринт 5 мин"))).clicked() {
        app.sprint.start();
    }
    if app.project.nodes.len() > 1 && ui.button(tr(app.lang, "Delete Node", "Удалить узел")).clicked() {
        app.delete_active_node();
    }
}