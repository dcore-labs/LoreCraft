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
            if let Some((name, node_count)) = &app.recovery_info {
                ui.label(format!("{}: {}", t(app.lang, "autosave.project"), name));
                ui.label(format!("{}: {}", t(app.lang, "autosave.nodes"), node_count));
            }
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
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let active_id = app.active_id;
            if let Some(id) = active_id {
                if let Some(node) = app.project.node_mut(id) {
                    ui.label(t(app.lang, "props.type"));
                    egui::ComboBox::from_id_salt(("inspector_kind", id))
                        .selected_text(node.kind.clone().label(app.lang))
                        .show_ui(ui, |ui| {
                            for kind in NodeKind::ALL {
                                ui.selectable_value(
                                    &mut node.kind,
                                    kind.clone(),
                                    kind.label(app.lang),
                                );
                            }
                        });
                    ui.label(t(app.lang, "props.name"));
                    ui.text_edit_singleline(&mut node.title);
                    ui.add(
                        egui::Slider::new(&mut node.width, 160.0..=720.0)
                            .step_by(10.0)
                            .suffix(" px")
                            .text(t(app.lang, "props.width")),
                    );
                    ui.label(t(app.lang, "node.content_hint"));
                    egui::ScrollArea::vertical()
                        .max_height(180.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::TextEdit::multiline(&mut node.content)
                                    .id(egui::Id::new("inspector_content_edit"))
                                    .desired_rows(6)
                                    .desired_width(ui.available_width()),
                            );
                        });
                    ui.separator();
                    ui.label(t(app.lang, "props.components"));
                    ui.horizontal(|ui| {
                        for (key, field, hidden) in [
                            ("comp.lore", &mut node.lore_note, &mut node.lore_hidden),
                            (
                                "comp.gameplay",
                                &mut node.gameplay_note,
                                &mut node.gameplay_hidden,
                            ),
                            (
                                "comp.reference",
                                &mut node.reference_note,
                                &mut node.reference_hidden,
                            ),
                        ] {
                            let enabled = field.is_some() && !*hidden;
                            if ui.selectable_label(enabled, t(app.lang, key)).clicked() {
                                if enabled {
                                    *hidden = true;
                                } else {
                                    *hidden = false;
                                    field.get_or_insert_with(String::new);
                                }
                            }
                        }
                    });
                    let lore_active = node.is_lore_active();
                    let gameplay_active = node.is_gameplay_active();
                    let reference_active = node.is_reference_active();
                    for (key, hint, field, active) in [
                        (
                            "comp.lore",
                            "comp.hint_lore",
                            &mut node.lore_note,
                            lore_active,
                        ),
                        (
                            "comp.gameplay",
                            "comp.hint_gameplay",
                            &mut node.gameplay_note,
                            gameplay_active,
                        ),
                        (
                            "comp.reference",
                            "comp.hint_reference",
                            &mut node.reference_note,
                            reference_active,
                        ),
                    ] {
                        if active {
                            if let Some(text) = field {
                                egui::CollapsingHeader::new(t(app.lang, key))
                                    .id_salt(("inspector_component", key, id))
                                    .default_open(true)
                                    .show(ui, |ui| {
                                        ui.add(
                                            egui::TextEdit::multiline(text)
                                                .desired_rows(3)
                                                .hint_text(t(app.lang, hint))
                                                .desired_width(ui.available_width()),
                                        );
                                    });
                            }
                        }
                    }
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
                            if let Some(id) = app.add_branch(src, kind) {
                                app.active_id = Some(id);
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
        });
}
