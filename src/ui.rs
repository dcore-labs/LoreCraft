use crate::app::{LoreCraftApp, Screen};
use crate::canvas;
use crate::templates;
use crate::theme;
use crate::tree;
use crate::welcome;
use eframe::egui;
use std::time::Duration;

pub fn render(app: &mut LoreCraftApp, ctx: &egui::Context) {
    match app.screen {
        Screen::Welcome => welcome::show(app, ctx),
        Screen::Editor => render_editor(app, ctx),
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

fn render_editor(app: &mut LoreCraftApp, ctx: &egui::Context) {
    let sprint_active = block_sprint_keys(app, ctx);
    let mut go_home = false;
    let mut save_clicked = false;
    let mut insert_template = false;

    // --- Верхняя панель ---
    egui::TopBottomPanel::top("editor_top").show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("← На главную").clicked() {
                go_home = true;
            }
            if ui.button("Сохранить").clicked() {
                save_clicked = true;
            }
            if ui.button("+ Узел").clicked() {
                app.add_node();
            }
            let zoom_pct = (app.project.zoom * 100.0) as i32;
            if ui.button(format!("Центр ({}%)", zoom_pct)).clicked() {
                app.center_active();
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
            ui.label(format!("Узлов: {}", app.project.nodes.len()));
        });
    });

    // --- Нижняя строка состояния ---
    let (words, minutes) = app.word_count_and_read_time();
    egui::TopBottomPanel::bottom("status_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.label(format!(
                "Слов: {}  |  Чтение: ~{} мин  |  {}",
                words, minutes, app.status_msg
            ));
        });
    });

    // --- Дерево слева ---
    let mut tree_clicked: Option<u64> = None;
    egui::SidePanel::left("tree_panel")
        .default_width(240.0)
        .show(ctx, |ui| {
            ui.add_space(6.0);
            ui.heading(&app.project.project_name);
            ui.separator();
            tree_clicked = tree::show(ui, &app.project, app.active_id);
        });

    if go_home {
        app.back_to_welcome();
        return;
    }
    if save_clicked {
        app.save_current_project();
    }
    if insert_template {
        if let Some(node) = app.active_node_mut() {
            templates::insert_skeleton(&mut node.content);
        }
    }
    if let Some(id) = tree_clicked {
        app.select_and_center(id);
    }

    // --- Холст ---
    egui::CentralPanel::default().show(ctx, |ui| {
        canvas::show(ui, &mut app.project, &mut app.canvas, &mut app.active_id);
    });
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

    // Регрессия: первый кадр редактора не должен зависать
    // (был deadlock: wants_keyboard_input() внутри ctx.input(...)).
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
}
