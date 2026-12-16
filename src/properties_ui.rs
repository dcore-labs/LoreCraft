use crate::app::{LoreCraftApp, Screen};
use crate::graph::NodeKind;
use crate::i18n::t;
use crate::templates;
use crate::theme;
use eframe::egui;
use std::time::Duration;

pub fn render_preferences(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.show_preferences {
        return;
    }
    let mut open = app.show_preferences;
    egui::Window::new(t(app.lang, "prefs.title"))
        .id(egui::Id::new("preferences_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .fixed_size(egui::vec2(300.0, 200.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(t(app.lang, "prefs.appearance"));
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(t(app.lang, "prefs.lang"));
                for (lang, label) in [
                    (crate::i18n::Lang::En, "English"),
                    (crate::i18n::Lang::Ru, "Русский"),
                ] {
                    if ui.selectable_label(app.lang == lang, label).clicked() {
                        app.lang = lang;
                        let mut prefs = crate::i18n::load_prefs();
                        prefs.lang = lang;
                        crate::i18n::save_prefs(&prefs);
                    }
                }
            });
            ui.separator();
            ui.label(t(app.lang, "prefs.font"));
            for (font, key) in [
                (crate::fonts::AppFont::JetBrainsMono, "font.jetbrains_mono"),
                (crate::fonts::AppFont::PtMono, "font.pt_mono"),
                (crate::fonts::AppFont::CourierPrime, "font.courier_prime"),
            ] {
                if ui.button(t(app.lang, key)).clicked() {
                    app.current_font = font;
                    crate::fonts::apply_font(ctx, font);
                    let mut prefs = crate::i18n::load_prefs();
                    prefs.font = font;
                    crate::i18n::save_prefs(&prefs);
                }
            }
        });
    app.show_preferences = open;
}

pub fn render_pending_action(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if let Some(action) = app.pending_action.clone() {
        egui::Window::new("Unsaved Changes")
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(t(app.lang, "modal.unsaved_body"));
                ui.horizontal(|ui| {
                    if ui.button(t(app.lang, "modal.save")).clicked() && app.save_current_project()
                    {
                        app.pending_action = None;
                        app.apply_pending(action.clone(), ctx);
                    }
                    ui.add_space(8.0);
                    if ui.button(t(app.lang, "modal.dont_save")).clicked() {
                        app.pending_action = None;
                        app.apply_pending(action.clone(), ctx);
                    }
                    ui.add_space(8.0);
                    if ui.button(t(app.lang, "modal.cancel")).clicked() {
                        app.pending_action = None;
                    }
                });
            });
    }
}

pub fn render_autosave_recovery(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.show_recovery_prompt {
        return;
    }
    egui::Window::new(t(app.lang, "autosave.title"))
        .id(egui::Id::new("autosave_recovery"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .show(ctx, |ui| {
            ui.label(t(app.lang, "autosave.prompt"));
            ui.horizontal(|ui| {
                if ui.button(t(app.lang, "autosave.restore")).clicked() {
                    app.recover_autosave();
                }
                if ui.button(t(app.lang, "autosave.discard")).clicked() {
                    app.discard_autosave();
                }
            });
        });
}

pub fn block_sprint_keys(app: &mut LoreCraftApp, ctx: &egui::Context) -> bool {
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

pub fn render_properties(app: &mut LoreCraftApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    if app.screen != Screen::Editor {
        ui.heading(t(app.lang, "props.title"));
        ui.separator();
        ui.label(t(app.lang, "props.no_document"));
        ui.label(
            egui::RichText::new(t(app.lang, "props.create_open"))
                .small()
                .weak(),
        );
        return;
    }
    ui.heading(t(app.lang, "props.title"));
    ui.separator();
    let active_id = app.active_id;
    if let Some(id) = active_id {
        if let Some(node) = app.project.node_mut(id) {
            ui.label(t(app.lang, "props.type"));
            egui::ComboBox::from_id_salt(("inspector_kind", id))
                .selected_text(node.kind.clone().label(app.lang))
                .show_ui(ui, |ui| {
                    for kind in NodeKind::ALL {
                        ui.selectable_value(&mut node.kind, kind.clone(), kind.label(app.lang));
                    }
                });
            ui.label(t(app.lang, "props.name"));
            ui.text_edit_singleline(&mut node.title);
        }
    }
    let (words, minutes) = app.word_count_and_read_time();
    ui.label(format!(
        "{}: {}  |  {}: ~{} {}",
        t(app.lang, "props.words"),
        words,
        t(app.lang, "props.read"),
        minutes,
        t(app.lang, "props.min")
    ));
    ui.add_space(6.0);
    let branch_src = app.active_id;
    ui.menu_button(t(app.lang, "props.add_branch"), |ui| {
        for kind in [
            NodeKind::Scene,
            NodeKind::Quest,
            NodeKind::Dialogue,
            NodeKind::Lore,
            NodeKind::End,
        ] {
            if ui.button(kind.label(app.lang)).clicked() {
                if let Some(src) = branch_src {
                    let has_plot_child = app.project.node(src).is_some_and(|node| {
                        node.outputs
                            .iter()
                            .filter_map(|p| p.target)
                            .filter_map(|id| app.project.node(id))
                            .any(|child| matches!(child.kind, NodeKind::Scene | NodeKind::End))
                    });
                    if kind != NodeKind::Scene || !has_plot_child {
                        let below = app
                            .canvas
                            .node_rects
                            .get(&src)
                            .map(|r| r.height() / app.project.zoom.max(0.01) + 50.0)
                            .unwrap_or(300.0);
                        let label = t(app.lang, "node.branch");
                        let title = kind.label(app.lang);
                        if let Some(id) =
                            app.project.add_typed_branch(src, kind, below, label, title)
                        {
                            crate::layout::auto_layout(&mut app.project);
                            app.active_id = Some(id);
                        }
                    }
                }
                ui.close_menu();
            }
        }
    });
    ui.add_space(4.0);
    if ui
        .add_sized(
            [ui.available_width(), 26.0],
            egui::Button::new(t(app.lang, "props.playtest")),
        )
        .clicked()
    {
        let id = app
            .active_id
            .or_else(|| app.project.nodes.first().map(|n| n.id));
        if let Some(id) = id {
            app.playtest.start(id);
        }
    }
    ui.add_space(4.0);
    if ui
        .add_sized(
            [ui.available_width(), 26.0],
            egui::Button::new(t(app.lang, "props.skeleton")),
        )
        .clicked()
    {
        let lang = app.lang;
        if let Some(node) = app.active_node_mut() {
            let kind = node.kind.clone();
            templates::insert_skeleton_for(kind, &mut node.content, lang);
        }
    }
    ui.add_space(4.0);
    if app.sprint.is_active() {
        let (m, s) = app.sprint.remaining_mm_ss();
        if ui
            .add_sized(
                [ui.available_width(), 26.0],
                egui::Button::new(format!(
                    "{} ({:02}:{:02})",
                    t(app.lang, "props.sprint_stop"),
                    m,
                    s
                )),
            )
            .clicked()
        {
            app.sprint.stop();
        }
        ui.colored_label(theme::ACCENT, t(app.lang, "props.sprint_lock"));
    } else if ui
        .add_sized(
            [ui.available_width(), 26.0],
            egui::Button::new(t(app.lang, "props.sprint_start")),
        )
        .clicked()
    {
        app.sprint.start();
    }
    if app.project.nodes.len() > 1 {
        ui.add_space(6.0);
        ui.separator();
        ui.add_space(4.0);
        if ui
            .add_sized(
                [ui.available_width(), 26.0],
                egui::Button::new(t(app.lang, "props.delete")),
            )
            .clicked()
        {
            app.delete_active_node();
        }
    }
}
