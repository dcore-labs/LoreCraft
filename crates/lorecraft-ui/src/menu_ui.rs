use crate::app::{LoreCraftApp, Screen};
use crate::i18n::t;
use crate::theme;
use eframe::egui;

pub fn render(app: &mut LoreCraftApp, ctx: &egui::Context) {
    egui::TopBottomPanel::top("menu_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            ui.menu_button(t(app.lang, "menu.file"), |ui| {
                if ui.button(t(app.lang, "project.new")).clicked() {
                    app.request_new_project();
                    ui.close_menu();
                }
                ui.separator();
                ui.menu_button(t(app.lang, "workspace.profile"), |ui| {
                    let game_selected = app.project.profile == crate::graph::WorkspaceProfile::Game;
                    if ui.selectable_label(game_selected, t(app.lang, "create_new_project.game")).clicked() {
                        app.project.profile = crate::graph::WorkspaceProfile::Game;
                        ui.close_menu();
                    }
                    let screenplay_selected = app.project.profile == crate::graph::WorkspaceProfile::Screenplay;
                    if ui.selectable_label(screenplay_selected, t(app.lang, "create_new_project.screenplay")).clicked() {
                        app.project.profile = crate::graph::WorkspaceProfile::Screenplay;
                        ui.close_menu();
                    }
                    let novel_selected = app.project.profile == crate::graph::WorkspaceProfile::Novel;
                    if ui.selectable_label(novel_selected, t(app.lang, "create_new_project.novel")).clicked() {
                        app.project.profile = crate::graph::WorkspaceProfile::Novel;
                        ui.close_menu();
                    }
                });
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
                if ui.button(t(app.lang, "menu.story_bible")).clicked() {
                    app.show_story_bible = !app.show_story_bible;
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "menu.characters")).clicked() {
                    app.left_tab = crate::app::LeftTab::Characters;
                    app.focus_mode = false;
                    ui.ctx().request_repaint();
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "menu.add_todo")).clicked() {
                    let source = app
                        .active_id
                        .filter(|id| app.project.node(*id).is_some_and(|node| node.kind != crate::graph::NodeKind::TitlePage))
                        .or_else(|| app.project.nodes.iter().find(|node| node.kind != crate::graph::NodeKind::TitlePage).map(|node| node.id));
                    if let Some(source) = source {
                        if let Some(id) = app.add_branch(source, crate::graph::NodeKind::Todo) {
                            app.select_and_center(id);
                        }
                    }
                    ui.close_menu();
                }
                if ui.add_enabled(app.history.can_undo(), egui::Button::new(t(app.lang, "edit.undo"))).clicked() {
                    app.undo();
                    ui.close_menu();
                }
                if ui.add_enabled(app.history.can_redo(), egui::Button::new(t(app.lang, "edit.redo"))).clicked() {
                    app.redo();
                    ui.close_menu();
                }
                if ui.button(crate::i18n::t(app.lang, "preferences...")).clicked() {
                    app.show_preferences = !app.show_preferences;
                    ui.close_menu();
                }
            });
            ui.menu_button(crate::i18n::t(app.lang, "menu.view"), |ui| {
                for (mode, key) in [(theme::ThemeMode::Dark, "view.theme_dark"), (theme::ThemeMode::Paper, "view.theme_paper")] {
                    if ui.selectable_label(app.theme_mode == mode, t(app.lang, key)).clicked() {
                        app.theme_mode = mode;
                        theme::configure_theme(ctx, mode);
                        let mut prefs = crate::i18n::load_prefs();
                        prefs.theme = mode;
                        crate::i18n::save_prefs(&prefs);
                        ui.close_menu();
                    }
                }
                ui.separator();
                if ui.selectable_label(app.show_minimap, t(app.lang, "view.minimap")).clicked() {
                    app.show_minimap = !app.show_minimap;
                    ui.close_menu();
                }
                ui.separator();
                let has_comments = app.has_comments();
                if ui.add_enabled(has_comments, egui::Button::new(t(app.lang, "comment.next"))).clicked() {
                    app.navigate_comment(true);
                    ui.close_menu();
                }
                if ui.add_enabled(has_comments, egui::Button::new(t(app.lang, "comment.prev"))).clicked() {
                    app.navigate_comment(false);
                    ui.close_menu();
                }
                ui.separator();
                if ui.selectable_label(app.reading_mode, t(app.lang, "view.reading_mode")).clicked() {
                    app.toggle_reading_mode();
                    ui.close_menu();
                }
                if ui.selectable_label(app.show_structure, t(app.lang, "menu.show_structure")).clicked() {
                    app.show_structure = !app.show_structure;
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "view.reset_camera")).clicked() {
                    app.center_active();
                    ui.close_menu();
                }
                if ui.button(t(app.lang, "view.toggle_font")).clicked() {
                    app.cycle_font(ctx);
                    ui.close_menu();
                }
                if ui.button(crate::i18n::t(app.lang, "menu.focus")).clicked() {
                    if let Some(id) =
                        app.active_id.filter(|id| app.project.node(*id).is_some_and(|node| node.kind == crate::graph::NodeKind::Drawing))
                    {
                        app.start_drawing_edit(id);
                    } else {
                        app.focus_mode = !app.focus_mode;
                    }
                    ui.ctx().request_repaint();
                    ui.close_menu();
                }
            });
            ui.add_enabled_ui(app.screen == Screen::Editor && app.has_open_project, |ui| {
                ui.menu_button(t(app.lang, "menu.playtest"), |ui| {
                    let root_id = app
                        .project
                        .nodes
                        .iter()
                        .find(|node| {
                            node.kind != crate::graph::NodeKind::TitlePage
                                && !app.project.nodes.iter().any(|source| source.outputs.iter().any(|output| output.target == Some(node.id)))
                        })
                        .map(|node| node.id)
                        .or_else(|| app.project.nodes.first().map(|node| node.id));
                    if ui.button(t(app.lang, "playtest.from_start")).clicked() {
                        if let Some(id) = root_id {
                            app.playtest.start(id);
                        }
                        ui.close_menu();
                    }
                    if ui.add_enabled(app.active_id.is_some(), egui::Button::new(t(app.lang, "playtest.from_selected"))).clicked() {
                        if let Some(id) = app.active_id {
                            app.playtest.start(id);
                        }
                        ui.close_menu();
                    }
                });
            });
            ui.menu_button(crate::i18n::t(app.lang, "menu.help"), |ui| {
                let palette = theme::palette(ui.ctx());
                let command_palette_label = crate::i18n::t(app.lang, "help.command_palette");
                let command_palette_enabled = app.screen == Screen::Editor && app.has_open_project;
                let command_palette_button = egui::Button::new(egui::RichText::new(command_palette_label).color(if command_palette_enabled {
                    palette.text
                } else {
                    palette.muted
                }))
                .fill(palette.inset)
                .stroke(egui::Stroke::new(1.0_f32, palette.border));
                if ui.add_enabled(command_palette_enabled, command_palette_button).clicked() {
                    crate::command_palette::open(app, ui.ctx());
                    ui.close_menu();
                }
                ui.separator();
                ui.label(crate::i18n::t(app.lang, "help.pan"));
                ui.label(crate::i18n::t(app.lang, "help.zoom"));
                ui.label(crate::i18n::t(app.lang, "help.edit"));
                ui.label(crate::i18n::t(app.lang, "help.focus"));
                ui.label(crate::i18n::t(app.lang, "help.reading"));
                ui.label(crate::i18n::t(app.lang, "help.command_palette"));
                ui.label(crate::i18n::t(app.lang, "help.save"));
                ui.separator();
                if ui.button(t(app.lang, "menu.about")).clicked() {
                    app.show_about = true;
                    ui.close_menu();
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let btn =
                    egui::Button::new(crate::i18n::t(app.lang, "menu.github")).stroke(egui::Stroke::new(1.0_f32, theme::palette(ui.ctx()).accent));
                if ui.add(btn).on_hover_text(crate::i18n::t(app.lang, "menu.github_tooltip")).clicked() {
                    ctx.open_url(egui::OpenUrl::new_tab(crate::i18n::GITHUB_URL));
                }
                let (star_rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                paint_star(ui.painter(), star_rect.center(), 6.0, egui::Color32::from_rgb(245, 190, 50));
                ui.label(egui::RichText::new(crate::i18n::t(app.lang, "menu.github_prompt")).small().color(theme::palette(ui.ctx()).muted));
            });
        });
    });
}

fn paint_star(painter: &egui::Painter, center: egui::Pos2, outer_radius: f32, color: egui::Color32) {
    let inner_radius = outer_radius * 0.45;
    let mut points = Vec::with_capacity(10);
    for index in 0..10 {
        let angle = -std::f32::consts::FRAC_PI_2 + index as f32 * std::f32::consts::PI / 5.0;
        let radius = if index % 2 == 0 { outer_radius } else { inner_radius };
        points.push(center + egui::vec2(angle.cos() * radius, angle.sin() * radius));
    }
    painter.add(egui::Shape::Path(egui::epaint::PathShape { points, closed: true, fill: color, stroke: egui::Stroke::NONE.into() }));
}
