use crate::app::{LoreCraftApp, Screen};
use crate::canvas;
use crate::graph::NodeKind;
use crate::templates;
use crate::theme;
use crate::tree;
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
            ui.menu_button("Файл", |ui| {
                if ui.button("Новый проект").clicked() {
                    app.create_new_project();
                    ui.close_menu();
                }
                if ui.button("Открыть...").clicked() {
                    app.open_project_dialog();
                    ui.close_menu();
                }
                if ui.button("Сохранить [Ctrl+S]").clicked() {
                    app.save_current_project();
                    ui.close_menu();
                }
                if ui.button("Закрыть проект").clicked() {
                    app.request_close_project();
                    ui.close_menu();
                }
            });
            ui.menu_button("Вид", |ui| {
                if ui.button("Сбросить камеру 100%").clicked() {
                    app.center_active();
                    ui.close_menu();
                }
                if ui.button("Переключить шрифт").clicked() {
                    app.cycle_font(ctx);
                    ui.close_menu();
                }
            });
            ui.menu_button("Справка", |ui| {
                ui.label("Пробел + ЛКМ: двигать холст");
                ui.label("Колёсико: зум");
                ui.label("Ctrl+S: сохранить");
                ui.label("Esc: отменить провод");
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn = egui::Button::new("Сообщество")
                    .stroke(egui::Stroke::new(1.0_f32, theme::ACCENT));
                if ui.add(btn).clicked() {
                    app.status_msg = "Ссылка на сообщество появится позже".to_string();
                }
            });
        });
    });

    egui::TopBottomPanel::top("tabs_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let home_sel = app.screen == Screen::Welcome;
            if ui.selectable_label(home_sel, "Главная").clicked() && app.screen != Screen::Welcome {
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

    egui::SidePanel::right("properties_panel")
        .default_width(250.0)
        .width_range(220.0..=320.0)
        .show(ctx, |ui| {
            render_properties(app, ui);
        });

    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label("Пробел + ЛКМ: двигать холст  |  Колёсико: зум  |  Ctrl+S: сохранить");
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

    if app.screen == Screen::Editor {
        let mut tree_clicked: Option<u64> = None;
        egui::SidePanel::left("tree_panel")
            .default_width(220.0)
            .show(ctx, |ui| {
                ui.add_space(6.0);
                ui.heading(&app.project.project_name);
                if ui.button("+ Узел").clicked() {
                    app.canvas.pending_add = true;
                }
                ui.separator();
                tree_clicked = tree::show(ui, &app.project, app.active_id);
            });
        if let Some(id) = tree_clicked {
            app.select_and_center(id);
        }
    }

    egui::CentralPanel::default().show(ctx, |ui| {
        match app.screen {
            Screen::Welcome => welcome::show(app, ui),
            Screen::Editor => {
                let _ = block_sprint_keys(app, ctx);
                canvas::show(ui, &mut app.project, &mut app.canvas, &mut app.active_id);
            }
        }
    });

    if let Some(action) = app.pending_action {
        egui::Window::new("Несохранённые изменения")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label("В проекте есть несохранённые изменения. Сохранить перед закрытием?");
                ui.horizontal(|ui| {
                    if ui.button("Сохранить").clicked() {
                        if app.save_current_project() {
                            app.pending_action = None;
                            match action {
                                crate::app::PendingAction::CloseProject => {
                                    app.close_project();
                                }
                                crate::app::PendingAction::ExitApp => {
                                    app.allow_close = true;
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                }
                            }
                        }
                    }
                    ui.add_space(8.0);
                    if ui.button("Не сохранять").clicked() {
                        app.pending_action = None;
                        match action {
                            crate::app::PendingAction::CloseProject => {
                                app.close_project();
                            }
                            crate::app::PendingAction::ExitApp => {
                                app.allow_close = true;
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        }
                    }
                    ui.add_space(8.0);
                    if ui.button("Отмена").clicked() {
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
        ui.heading("Свойства");
        ui.separator();
        ui.label("Нет открытого документа");
        ui.label(
            egui::RichText::new("Создайте или откройте .lorecraft")
                .small()
                .weak(),
        );
        return;
    }
    ui.heading("Свойства узла");
    ui.separator();
    let active_id = app.active_id;
    if let Some(id) = active_id {
        if let Some(node) = app.project.node_mut(id) {
            ui.label("Тип узла");
            egui::ComboBox::from_id_salt(("inspector_kind", id))
                .selected_text(node.kind.clone().label())
                .show_ui(ui, |ui| {
                    for kind in NodeKind::ALL {
                        ui.selectable_value(&mut node.kind, kind.clone(), kind.label());
                    }
                });
            ui.label("Заголовок");
            ui.text_edit_singleline(&mut node.title);
        }
    }
    let (words, minutes) = app.word_count_and_read_time();
    ui.label(format!("Слов: {}  |  Чтение: ~{} мин", words, minutes));
    ui.add_space(8.0);
    if ui.button("Каркас").clicked() {
        if let Some(node) = app.active_node_mut() {
            templates::insert_skeleton(&mut node.content);
        }
    }
    if app.sprint.is_active() {
        let (m, s) = app.sprint.remaining_mm_ss();
        if ui.button(format!("Стоп спринт ({:02}:{:02})", m, s)).clicked() {
            app.sprint.stop();
        }
        ui.colored_label(theme::ACCENT, "Backspace и Delete отключены");
    } else if ui.button("Спринт 5 мин").clicked() {
        app.sprint.start();
    }
    if app.project.nodes.len() > 1 && ui.button("Удалить узел").clicked() {
        app.delete_active_node();
    }
}

#[cfg(test)]
mod editor_render_tests {
    use super::*;
    use crate::graph::{LoreCraftProject, NodeKind};

    fn run_app(app: &mut LoreCraftApp, frames: usize) {
        let ctx = egui::Context::default();
        for f in 0..frames {
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1080.0, 720.0),
                )),
                time: Some(f as f64 / 60.0),
                predicted_dt: 1.0 / 60.0,
                ..Default::default()
            };
            let _ = ctx.run(input, |c| render(app, c));
        }
    }

    #[test]
    fn editor_first_frames_new_project() {
        let mut app = LoreCraftApp::default();
        app.project = LoreCraftProject::new_empty("Тест");
        app.active_id = app.project.nodes.first().map(|n| n.id);
        app.screen = Screen::Editor;
        run_app(&mut app, 5);
    }

    #[test]
    fn editor_with_branch_and_cycle() {
        let mut app = LoreCraftApp::default();
        let mut p = LoreCraftProject::new_empty("Тест2");
        let a = p.nodes[0].id;
        let b = p.add_branch(a, 300.0).unwrap();
        let c = p.add_node(NodeKind::Dialogue, "Диалог", [100.0, 600.0]);
        p.connect(b, p.node(b).unwrap().outputs.first().map(|o| o.id).unwrap_or(0), a);
        let _ = c;
        app.project = p;
        app.active_id = Some(a);
        app.screen = Screen::Editor;
        run_app(&mut app, 5);
    }

    #[test]
    fn welcome_first_frames() {
        let mut app = LoreCraftApp::default();
        app.screen = Screen::Welcome;
        run_app(&mut app, 5);
    }
}
