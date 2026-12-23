use crate::app::{LoreCraftApp, Screen};
use crate::canvas;
use crate::i18n::t;
use crate::templates;

use crate::welcome;
use eframe::egui;
use std::time::{Duration, Instant};

const MAX_VISIBLE_PRIMARY_OPTION_CHIPS: usize = 3;

type PrimaryOptionChip = (u64, u64, String, String);

fn split_primary_option_chips(chips: &[PrimaryOptionChip]) -> (&[PrimaryOptionChip], &[PrimaryOptionChip]) {
    let visible = chips.len().min(MAX_VISIBLE_PRIMARY_OPTION_CHIPS);
    chips.split_at(visible)
}

fn show_primary_option_chip(ui: &mut egui::Ui, app: &mut LoreCraftApp, palette: crate::theme::Palette, chip: &PrimaryOptionChip) {
    let (choice_id, primary_id, label, hover_text) = chip;
    let kind = app.project.node(*primary_id).map(|node| node.kind).unwrap_or(crate::graph::NodeKind::Option);
    let fill = palette.node_color(kind);
    let text_color = palette.header_text_color(kind);
    let response = ui
        .add(egui::Button::new(egui::RichText::new(label).color(text_color)).fill(fill).stroke(egui::Stroke::new(1.0_f32, palette.border)))
        .on_hover_text(hover_text);
    if response.clicked() {
        let target = if kind == crate::graph::NodeKind::Option { *primary_id } else { *choice_id };
        app.select_and_center(target);
    }
}

fn project_tab_name(app: &LoreCraftApp) -> String {
    if let Some(name) = app.project_path.as_ref().and_then(|path| path.file_name()).and_then(|name| name.to_str()) {
        return name.to_string();
    }
    let project_name = app.project.project_name.trim();
    if project_name.is_empty() || project_name == "tab.untitled" {
        t(app.lang, "tab.untitled").to_string()
    } else {
        project_name.to_string()
    }
}

pub fn render(app: &mut LoreCraftApp, ctx: &egui::Context) {
    let active_before = app.active_id;
    let wants_keyboard_input = ctx.wants_keyboard_input();
    let f11 = ctx.input(|i| i.key_pressed(egui::Key::F11));
    let (close_requested, save, undo, redo, f10, f5, f6, f2, escape, cmd_k) = ctx.input(|i| {
        let ctrl = i.modifiers.ctrl;
        let command = i.modifiers.command;
        (
            i.viewport().close_requested(),
            i.key_pressed(egui::Key::S) && ctrl,
            i.key_pressed(egui::Key::Z) && ctrl && !i.modifiers.shift,
            i.key_pressed(egui::Key::Y) && ctrl || i.key_pressed(egui::Key::Z) && ctrl && i.modifiers.shift,
            i.key_pressed(egui::Key::F10),
            i.key_pressed(egui::Key::F5),
            i.key_pressed(egui::Key::F6),
            i.key_pressed(egui::Key::F2),
            i.key_pressed(egui::Key::Escape),
            i.key_pressed(egui::Key::K) && (ctrl || command),
        )
    });
    if app.screen == Screen::Editor && escape && app.editing_drawing_id.is_some() {
        app.stop_drawing_edit();
    }
    if app.screen == Screen::Editor && !wants_keyboard_input {
        if f10 {
            app.toggle_reading_mode();
        }
        if f5 {
            let root = crate::playtest::story_start(&app.project);
            if let Some(id) = root {
                app.playtest.start(id);
            }
        }
        if f6 {
            if let Some(id) = app.active_id {
                app.playtest.start(id);
            }
        }
        if f2 {
            if let Some(id) = app.active_id {
                ctx.data_mut(|d| {
                    d.insert_temp(egui::Id::new("tree_rename_active"), id);
                    d.insert_temp(egui::Id::new("tree_rename_focus"), true);
                });
            }
        }
    }
    if app.screen == Screen::Editor && app.has_open_project && cmd_k {
        crate::command_palette::toggle(app, ctx);
    }
    if close_requested && app.is_dirty() && !app.allow_close {
        ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        app.pending_action = Some(crate::app::PendingAction::ExitApp);
    }

    if app.screen == Screen::Editor && save {
        app.save_current_project();
    }
    if app.poll_external_file_change() {
        ctx.request_repaint();
    }
    if app.screen == Screen::Editor && !wants_keyboard_input {
        if undo && app.history.can_undo() {
            app.undo();
        } else if redo && app.history.can_redo() {
            app.redo();
        }
    }

    if app.screen == Screen::Editor && f11 {
        if let Some(id) = app.active_id.filter(|id| app.project.node(*id).is_some_and(|node| node.kind == crate::graph::NodeKind::Drawing)) {
            if app.editing_drawing_id == Some(id) {
                app.stop_drawing_edit();
            } else {
                app.start_drawing_edit(id);
            }
        } else {
            app.focus_mode = !app.focus_mode;
        }
        ctx.request_repaint();
    }

    render_titlebar(app, ctx);
    crate::properties_ui::render_preferences(app, ctx);

    egui::TopBottomPanel::top("tabs_bar").show(ctx, |ui| {
        ui.horizontal(|ui| {
            let home_sel = app.screen == Screen::Welcome;
            if ui.selectable_label(home_sel, crate::i18n::t(app.lang, "tab.home")).clicked() && app.screen != Screen::Welcome {
                app.back_to_welcome();
            }
            if app.has_open_project {
                let name = project_tab_name(app);
                let _tab_id = "project_tab";
                let is_selected = app.screen == Screen::Editor;
                let tab_name = if app.is_dirty() { format!("{}*", name) } else { name };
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
        egui::SidePanel::left("tree_panel").resizable(true).default_width(240.0).width_range(180.0..=360.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.selectable_label(app.left_tab == crate::app::LeftTab::Tree, t(app.lang, "tree.title")).clicked() {
                    app.left_tab = crate::app::LeftTab::Tree;
                }
                if ui.selectable_label(app.left_tab == crate::app::LeftTab::Characters, t(app.lang, "menu.characters")).clicked() {
                    app.left_tab = crate::app::LeftTab::Characters;
                }
            });
            ui.separator();
            if app.left_tab == crate::app::LeftTab::Characters {
                crate::characters_ui::render_panel(app, ui);
            } else {
                ui.add_space(6.0);
                ui.heading(t(app.lang, "tree.title"));
                ui.separator();
                ui.add_sized(
                    [ui.available_width(), 18.0],
                    egui::Label::new(egui::RichText::new(&app.project.project_name).small().color(crate::theme::palette(ctx).muted)).truncate(),
                );
                if let Some(action) = crate::tree::show(ui, &app.project, app.active_id, app.lang, &mut app.collapsed_nodes, app.reading_mode) {
                    match action {
                        crate::tree::TreeAction::Add => app.create_node_open = true,
                        crate::tree::TreeAction::CreateBranch(id) => {
                            app.active_id = Some(id);
                            app.create_node_open = true;
                        }
                        crate::tree::TreeAction::Select(id) => app.select_and_center(id),
                        crate::tree::TreeAction::Delete(id) => {
                            app.active_id = Some(id);
                            app.delete_active_node();
                        }
                        crate::tree::TreeAction::ToggleCollapse => {}
                        crate::tree::TreeAction::StartRename(id) => ctx.data_mut(|d| {
                            d.insert_temp(egui::Id::new("tree_rename_active"), id);
                            d.insert_temp(egui::Id::new("tree_rename_focus"), true);
                        }),
                        crate::tree::TreeAction::Rename(id, title) => {
                            if let Some(node) = app.project.node_mut(id) {
                                node.title = title;
                            }
                        }
                        crate::tree::TreeAction::MoveUp(id) => {
                            if app.project.move_node_up(id) {
                                app.canvas.invalidate_layout();
                            }
                        }
                        crate::tree::TreeAction::MoveDown(id) => {
                            if app.project.move_node_down(id) {
                                app.canvas.invalidate_layout();
                            }
                        }
                    }
                }
            }
        });
    }

    // Properties panel: show except when in Editor + focus_mode
    if !(app.screen == Screen::Editor && app.focus_mode) {
        egui::SidePanel::right("properties_panel").default_width(250.0).width_range(220.0..=320.0).show(ctx, |ui| {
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
                    ui.label(format!("{} {}", crate::i18n::t(app.lang, "status.nodes"), app.project.nodes.len()));
                }
                ui.add(egui::Label::new(app.status_msg.as_str()).truncate());
            });
        });
    });

    // Effects footer: active mode chips and persistent canonical primary-option chips.
    let primary_option_chips: Vec<PrimaryOptionChip> = app
        .project
        .nodes
        .iter()
        .filter(|node| node.kind == crate::graph::NodeKind::Choice)
        .filter_map(|choice| {
            let primary_id = choice.primary_option_id?;
            let choice_title = if choice.title.trim().is_empty() {
                format!("{} #{}", crate::i18n::node_label(crate::graph::NodeKind::Choice, app.lang), choice.id)
            } else {
                choice.title.clone()
            };
            let option_title = app
                .project
                .node(primary_id)
                .map(|option| {
                    if option.title.trim().is_empty() {
                        format!("{} #{}", crate::i18n::node_label(crate::graph::NodeKind::Option, app.lang), option.id)
                    } else {
                        option.title.clone()
                    }
                })
                .unwrap_or_else(|| format!("#{}", primary_id));
            let label = option_title.clone();
            let hover_text = format!("{}: {} → {}", t(app.lang, "effects.canonical_option"), choice_title, option_title);
            Some((choice.id, primary_id, label, hover_text))
        })
        .collect();
    let drawing_edit_label = app.editing_drawing_id.map(|id| {
        let name = app
            .project
            .node(id)
            .map(|node| if node.title.trim().is_empty() { format!("#{}", id) } else { format!("{} (#{})", node.title, id) })
            .unwrap_or_else(|| format!("#{}", id));
        format!("{}: {}", t(app.lang, "effects.drawing_edit"), name)
    });
    let playing_audio = app.audio.is_playing();
    if playing_audio.is_some() {
        ctx.request_repaint_after(Duration::from_millis(200));
    }
    let has_mode_chip = app.reading_mode || app.show_structure || drawing_edit_label.is_some();
    let has_audio_chip = playing_audio.is_some();
    let mut central_rect = egui::Rect::NOTHING;
    egui::CentralPanel::default().show(ctx, |ui| {
        central_rect = ui.max_rect();
        match app.screen {
            Screen::Welcome => welcome::show(app, ui),
            Screen::Editor => {
                if app.focus_mode {
                    let (words, minutes) = app.word_count_and_read_time();
                    let lang = app.lang;
                    if app.active_id.is_some_and(|id| app.project.node(id).is_some()) {
                        let focus_state = crate::focus::FocusState {
                            sprint: &mut app.sprint,
                            view_mode: &mut app.focus_view_mode,
                            history: &mut app.history,
                            words,
                            minutes,
                        };
                        let output = crate::focus::show(ui, &mut app.project, &mut app.active_id, lang, focus_state);
                        let crate::focus::FocusOutput { exit, toggle_sprint, insert_skeleton } = output;
                        if exit {
                            app.focus_mode = false;
                            ctx.request_repaint();
                        }
                        if toggle_sprint {
                            if app.sprint.is_active() {
                                app.sprint.stop();
                            } else {
                                app.sprint.start();
                            }
                        }
                        if insert_skeleton {
                            if let Some(node) = app.active_node_mut() {
                                let kind = node.kind;
                                templates::insert_skeleton_for(kind, &mut node.content, lang);
                            }
                        }
                    } else {
                        app.focus_mode = false;
                        ctx.request_repaint();
                    }
                } else {
                    let _ = crate::properties_ui::block_sprint_keys(app, ctx);
                    if let Some(action) = canvas::show(
                        ui,
                        &mut app.project,
                        &mut app.canvas,
                        &mut app.active_id,
                        &mut app.editing_drawing_id,
                        app.lang,
                        app.edge_style,
                        app.reading_mode,
                        app.show_structure,
                        app.project_path.as_deref(),
                        playing_audio.as_ref().map(|(id, _)| *id),
                    ) {
                        match action {
                            canvas::CanvasAction::CreateBranch(id) => {
                                app.active_id = Some(id);
                                app.create_node_open = true;
                            }
                            canvas::CanvasAction::Rename(id) => {
                                app.active_id = Some(id);
                                ctx.data_mut(|d| d.insert_temp(egui::Id::new("inspector_title_focus"), true));
                                ctx.request_repaint();
                            }
                            canvas::CanvasAction::Delete(id) => {
                                app.active_id = Some(id);
                                app.delete_active_node();
                            }
                            canvas::CanvasAction::EditDrawing(id) => {
                                app.start_drawing_edit(id);
                            }
                            canvas::CanvasAction::DrawingStrokeFinished => {
                                app.history.record(&app.project, app.active_id);
                            }
                        }
                    }
                    if let Some(node_id) = ui.ctx().data_mut(|data| data.remove_temp::<u64>(crate::node_ui::audio_toggle_request_id())) {
                        app.toggle_material_audio(node_id);
                    }
                }
            }
        }
    });

    // Effects footer: a slim overlay anchored inside the canvas so chips never shift the viewport.
    let mut footer_rect = egui::Rect::NOTHING;
    if app.screen == Screen::Editor
        && !app.focus_mode
        && central_rect.is_positive()
        && (has_mode_chip || has_audio_chip || !primary_option_chips.is_empty())
    {
        let palette = crate::theme::palette(ctx);
        let max_width = (central_rect.width() - 16.0).max(120.0);
        let footer_response = egui::Area::new(egui::Id::new("effects_footer_overlay"))
            .order(egui::Order::Foreground)
            .pivot(egui::Align2::LEFT_BOTTOM)
            .fixed_pos(central_rect.left_bottom() + egui::vec2(8.0, -8.0))
            .show(ctx, |ui| {
                ui.set_max_width(max_width);
                egui::Frame::new()
                    .fill(palette.panel)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
                    .corner_radius(egui::CornerRadius::same(6))
                    .inner_margin(egui::Margin::symmetric(8, 4))
                    .show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if app.reading_mode {
                                let chip = ui
                                    .selectable_label(true, egui::RichText::new(t(app.lang, "effects.reading_mode")).strong())
                                    .on_hover_text(t(app.lang, "view.reading_mode"));
                                if chip.clicked() {
                                    app.toggle_reading_mode();
                                }
                            }
                            if app.show_structure {
                                let chip = ui
                                    .selectable_label(true, egui::RichText::new(t(app.lang, "effects.show_structure")).strong())
                                    .on_hover_text(t(app.lang, "menu.show_structure"));
                                if chip.clicked() {
                                    app.show_structure = false;
                                }
                            }
                            if let Some(label) = &drawing_edit_label {
                                let chip = ui.selectable_label(true, egui::RichText::new(label).strong()).on_hover_text(t(app.lang, "drawing.done"));
                                if chip.clicked() {
                                    app.stop_drawing_edit();
                                }
                            }
                            if has_mode_chip && has_audio_chip {
                                ui.separator();
                            }
                            if let Some((_, label)) = &playing_audio {
                                let chip_text = format!("{}: {}", t(app.lang, "audio.playing_chip"), label);
                                let chip =
                                    ui.selectable_label(true, egui::RichText::new(chip_text).strong()).on_hover_text(t(app.lang, "audio.stop"));
                                if chip.clicked() {
                                    app.stop_audio();
                                }
                            }
                            if (has_mode_chip || has_audio_chip) && !primary_option_chips.is_empty() {
                                ui.separator();
                            }
                            let (visible_chips, hidden_chips) = split_primary_option_chips(&primary_option_chips);
                            for chip in visible_chips {
                                show_primary_option_chip(ui, app, palette, chip);
                            }
                            if !hidden_chips.is_empty() {
                                let more_tooltip = t(app.lang, "effects.more_canonical_options");
                                let more = ui.menu_button(format!("+{}", hidden_chips.len()), |ui| {
                                    ui.set_min_width(180.0);
                                    for chip in hidden_chips {
                                        show_primary_option_chip(ui, app, palette, chip);
                                    }
                                });
                                more.response.on_hover_text(more_tooltip);
                            }
                        });
                    });
            });
        footer_rect = footer_response.response.rect;
    }

    crate::minimap::show(app, ctx, central_rect, footer_rect);
    crate::command_palette::show(app, ctx);

    if app.editing_drawing_id.is_none() {
        app.history.end_scope();
    }

    if app.screen == Screen::Editor && app.playtest.open {
        if let Some(jump_id) = crate::playtest::show(ctx, &app.project, &mut app.playtest, app.lang) {
            app.select_and_center(jump_id);
        }
    }

    crate::properties_ui::render_pending_action(app, ctx);
    crate::properties_ui::render_create_node(app, ctx);
    crate::properties_ui::render_autosave_recovery(app, ctx);
    crate::properties_ui::render_new_project_dialog(app, ctx);
    crate::properties_ui::render_external_change(app, ctx);
    render_about(app, ctx);
    crate::story_bible::show(app, ctx);
    render_resize_borders(ctx);

    if app.active_id != active_before {
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.surrender_focus(id);
            }
        });
    }

    let pointer_down = ctx.input(|i| i.pointer.any_down());
    let now = Instant::now();
    app.history.observe(&app.project, app.active_id, pointer_down, now);
    app.autosave_if_due(now);
    if app.has_open_project {
        let until_autosave = Duration::from_secs(30).saturating_sub(now.duration_since(app.last_autosave));
        let mut next_tick = if app.history.has_debounced_change() { until_autosave.min(Duration::from_millis(500)) } else { until_autosave };
        if app.project_path.is_some() && app.file_stamp.is_some() && !app.external_change_pending {
            let until_check = Duration::from_millis(1500).saturating_sub(app.last_file_check.elapsed());
            next_tick = next_tick.min(until_check);
        }
        ctx.request_repaint_after(next_tick);
    }
}

const TITLEBAR_HEIGHT: f32 = 32.0;
const TITLEBAR_ICON_SIZE: f32 = 18.0;
const RESIZE_BORDER_THICKNESS: f32 = 6.0;
const RESIZE_CORNER_SIZE: f32 = 12.0;

#[derive(Clone, Copy)]
enum WindowControl {
    Minimize,
    MaximizeOrRestore(bool),
    Close,
}

fn render_titlebar(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if app.mascot_texture.is_none() {
        app.mascot_texture = crate::theme::load_mascot_texture(ctx);
    }
    let palette = crate::theme::palette(ctx);
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    egui::TopBottomPanel::top("titlebar")
        .exact_height(TITLEBAR_HEIGHT)
        .frame(egui::Frame::new().fill(palette.panel).inner_margin(egui::Margin::symmetric(6, 0)))
        .show(ctx, |ui| {
            let panel_rect = ui.max_rect();
            let mut drag_rect = egui::Rect::NOTHING;
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                if let Some(texture) = &app.mascot_texture {
                    ui.add(
                        egui::Image::new(texture)
                            .fit_to_exact_size(egui::vec2(TITLEBAR_ICON_SIZE, TITLEBAR_ICON_SIZE))
                            .corner_radius(egui::CornerRadius::same(4)),
                    );
                }
                ui.add_space(2.0);
                crate::menu_ui::show_menus(app, ctx, ui);
                let left_edge = ui.min_rect().right() + 4.0;
                let right_start = ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        if window_control(ui, palette, app.lang, WindowControl::Close).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                        }
                        if window_control(ui, palette, app.lang, WindowControl::MaximizeOrRestore(maximized)).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                        }
                        if window_control(ui, palette, app.lang, WindowControl::Minimize).clicked() {
                            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                        }
                        let github_button = egui::Button::new(egui::RichText::new(t(app.lang, "menu.github")).color(palette.text))
                            .fill(palette.inset)
                            .stroke(egui::Stroke::new(1.0_f32, palette.accent));
                        if ui.add(github_button).on_hover_text(t(app.lang, "menu.github_tooltip")).clicked() {
                            ctx.open_url(egui::OpenUrl::new_tab(crate::i18n::GITHUB_URL));
                        }
                        let (star_rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        paint_star(ui.painter(), star_rect.center(), 6.0, egui::Color32::from_rgb(245, 190, 50));
                        ui.label(egui::RichText::new(t(app.lang, "menu.github_prompt")).small().color(palette.muted));
                        ui.cursor().min.x
                    })
                    .inner;
                drag_rect = egui::Rect::from_min_max(egui::pos2(left_edge, panel_rect.top()), egui::pos2(right_start - 4.0, panel_rect.bottom()));
            });
            if drag_rect.width() > 16.0 {
                let response = ui.interact(drag_rect, egui::Id::new("titlebar_drag_area"), egui::Sense::click_and_drag());
                if response.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }
                if response.double_clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!maximized));
                }
            }
        });
}

fn window_control(ui: &mut egui::Ui, palette: crate::theme::Palette, lang: crate::i18n::Lang, kind: WindowControl) -> egui::Response {
    let size = egui::vec2(36.0, TITLEBAR_HEIGHT - 8.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = response.hovered();
    let pressed = response.is_pointer_button_down_on();
    let is_close = matches!(kind, WindowControl::Close);
    let background = if hovered && pressed {
        if is_close {
            egui::Color32::from_rgb(156, 30, 40)
        } else {
            palette.selected
        }
    } else if hovered {
        if is_close {
            egui::Color32::from_rgb(196, 43, 55)
        } else {
            palette.hover
        }
    } else {
        egui::Color32::TRANSPARENT
    };
    if background != egui::Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, egui::CornerRadius::same(4), background);
    }
    let icon_color = if hovered && is_close { egui::Color32::WHITE } else { palette.text };
    let stroke = egui::Stroke::new(1.25_f32, icon_color);
    let center = rect.center();
    let painter = ui.painter();
    match kind {
        WindowControl::Minimize => {
            painter.line_segment([egui::pos2(center.x - 5.0, center.y + 0.5), egui::pos2(center.x + 5.0, center.y + 0.5)], stroke);
        }
        WindowControl::MaximizeOrRestore(false) => {
            let square = egui::Rect::from_center_size(center, egui::vec2(10.0, 10.0));
            painter.rect_stroke(square, egui::CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
        }
        WindowControl::MaximizeOrRestore(true) => {
            let back = egui::Rect::from_min_max(egui::pos2(center.x - 5.0, center.y - 4.0), egui::pos2(center.x + 4.0, center.y + 5.0));
            let front = egui::Rect::from_min_max(egui::pos2(center.x - 4.0, center.y - 5.0), egui::pos2(center.x + 5.0, center.y + 4.0));
            painter.rect_stroke(back, egui::CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
            painter.rect_filled(front, egui::CornerRadius::same(1), palette.panel);
            painter.rect_stroke(front, egui::CornerRadius::same(1), stroke, egui::StrokeKind::Inside);
        }
        WindowControl::Close => {
            let offset = 5.0;
            painter.line_segment([egui::pos2(center.x - offset, center.y - offset), egui::pos2(center.x + offset, center.y + offset)], stroke);
            painter.line_segment([egui::pos2(center.x - offset, center.y + offset), egui::pos2(center.x + offset, center.y - offset)], stroke);
        }
    }
    let tooltip = match kind {
        WindowControl::Minimize => t(lang, "window.minimize"),
        WindowControl::MaximizeOrRestore(true) => t(lang, "window.restore"),
        WindowControl::MaximizeOrRestore(false) => t(lang, "window.maximize"),
        WindowControl::Close => t(lang, "window.close"),
    };
    response.on_hover_text(tooltip)
}

fn render_resize_borders(ctx: &egui::Context) {
    let maximized = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    if maximized {
        return;
    }
    let screen = ctx.screen_rect();
    if !screen.is_positive() {
        return;
    }
    let t = RESIZE_BORDER_THICKNESS;
    let c = RESIZE_CORNER_SIZE;
    let left = screen.left();
    let right = screen.right();
    let top = screen.top();
    let bottom = screen.bottom();
    let handles = [
        (
            egui::Rect::from_min_max(egui::pos2(left, top), egui::pos2(left + c, top + c)),
            egui::ResizeDirection::NorthWest,
            egui::CursorIcon::ResizeNorthWest,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(right - c, top), egui::pos2(right, top + c)),
            egui::ResizeDirection::NorthEast,
            egui::CursorIcon::ResizeNorthEast,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(left, bottom - c), egui::pos2(left + c, bottom)),
            egui::ResizeDirection::SouthWest,
            egui::CursorIcon::ResizeSouthWest,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(right - c, bottom - c), egui::pos2(right, bottom)),
            egui::ResizeDirection::SouthEast,
            egui::CursorIcon::ResizeSouthEast,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(left + c, top), egui::pos2(right - c, top + t)),
            egui::ResizeDirection::North,
            egui::CursorIcon::ResizeNorth,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(left + c, bottom - t), egui::pos2(right - c, bottom)),
            egui::ResizeDirection::South,
            egui::CursorIcon::ResizeSouth,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(left, top + c), egui::pos2(left + t, bottom - c)),
            egui::ResizeDirection::West,
            egui::CursorIcon::ResizeWest,
        ),
        (
            egui::Rect::from_min_max(egui::pos2(right - t, top + c), egui::pos2(right, bottom - c)),
            egui::ResizeDirection::East,
            egui::CursorIcon::ResizeEast,
        ),
    ];
    egui::Area::new(egui::Id::new("window_resize_borders")).order(egui::Order::Foreground).fixed_pos(screen.min).show(ctx, |ui| {
        ui.set_min_size(screen.size());
        let primary_pressed = ctx.input(|i| i.pointer.primary_pressed());
        for (index, (rect, direction, cursor)) in handles.into_iter().enumerate() {
            if !rect.is_positive() {
                continue;
            }
            let response = ui.interact(rect, egui::Id::new(("window_resize_border", index)), egui::Sense::click_and_drag());
            if response.hovered() {
                ctx.set_cursor_icon(cursor);
                if primary_pressed {
                    ctx.send_viewport_cmd(egui::ViewportCommand::BeginResize(direction));
                }
            }
        }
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

fn render_about(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.show_about {
        return;
    }
    if app.mascot_texture.is_none() {
        app.mascot_texture = crate::theme::load_mascot_texture(ctx);
    }
    let mut open = app.show_about;
    let lang = app.lang;
    let palette = crate::theme::palette(ctx);
    egui::Window::new(t(lang, "about.title"))
        .id(egui::Id::new("about_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(340.0);
            ui.vertical_centered(|ui| {
                if let Some(tex) = &app.mascot_texture {
                    ui.add(egui::Image::new(tex).fit_to_exact_size(egui::vec2(64.0, 64.0)).corner_radius(14.0));
                    ui.add_space(8.0);
                }
                ui.allocate_ui_with_layout(egui::vec2(180.0, 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.heading(egui::RichText::new("LoreCraft").strong().color(palette.text));
                    ui.add_space(8.0);
                    egui::Frame::new()
                        .fill(palette.inset)
                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                        .corner_radius(egui::CornerRadius::same(4))
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(egui::RichText::new(format!("v{}", env!("CARGO_PKG_VERSION"))).small().color(palette.muted));
                        });
                });
                ui.add_space(4.0);
                ui.label(egui::RichText::new(t(lang, "about.tagline")).small().color(palette.muted));
                ui.add_space(12.0);
            });
            egui::Grid::new("about_metadata").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                for (label_key, value) in
                    [("about.author", "D-Core Labs"), ("about.license", "MIT / Apache-2.0"), ("about.built_with", "Pure Rust (eframe / egui)")]
                {
                    ui.label(egui::RichText::new(t(lang, label_key)).color(palette.muted));
                    ui.label(egui::RichText::new(value).color(palette.text));
                    ui.end_row();
                }
            });
            ui.add_space(10.0);
            ui.separator();
            ui.add_space(4.0);
            ui.vertical_centered(|ui| {
                ui.add(
                    egui::Hyperlink::from_label_and_url(egui::RichText::new(t(lang, "about.github")).color(palette.accent), crate::i18n::GITHUB_URL)
                        .open_in_new_tab(true),
                );
            });
        });
    app.show_about = open;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unsaved_project_tab_uses_project_name() {
        let mut app = LoreCraftApp::default();
        app.project.project_name = "My First Story".into();
        assert_eq!(project_tab_name(&app), "My First Story");
        app.project_path = Some(std::path::PathBuf::from("/tmp/saved_story.lorecraft"));
        assert_eq!(project_tab_name(&app), "saved_story.lorecraft");
    }

    #[test]
    fn effects_footer_keeps_three_option_chips_and_collapses_the_rest() {
        let chips: Vec<PrimaryOptionChip> = (0..5).map(|id| (id, id + 10, format!("Option {id}"), String::new())).collect();
        let (visible, hidden) = split_primary_option_chips(&chips);
        assert_eq!(visible.len(), 3);
        assert_eq!(hidden.len(), 2);
        assert_eq!(visible.iter().map(|chip| chip.0).collect::<Vec<_>>(), vec![0, 1, 2]);
        assert_eq!(hidden.iter().map(|chip| chip.0).collect::<Vec<_>>(), vec![3, 4]);
        let (visible, hidden) = split_primary_option_chips(&chips[..2]);
        assert_eq!(visible.len(), 2);
        assert!(hidden.is_empty());
    }
}
