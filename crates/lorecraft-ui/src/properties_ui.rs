use crate::app::{LoreCraftApp, Screen};
use crate::graph::{NodeKind, WorkspaceProfile};
use crate::i18n::t;
use crate::templates;
use crate::theme;
use eframe::egui;
use std::time::Duration;

pub fn handle_delete_next_word(ui: &egui::Ui, id: egui::Id, text: &mut String) -> bool {
    crate::text_nav::handle_text_nav(ui, id, text)
}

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
        .fixed_size(egui::vec2(300.0, 270.0))
        .open(&mut open)
        .show(ctx, |ui| {
            ui.label(t(app.lang, "prefs.appearance"));
            ui.separator();
            ui.horizontal(|ui| {
                ui.label(t(app.lang, "prefs.lang"));
                for (lang, label) in [(crate::i18n::Lang::En, "English"), (crate::i18n::Lang::Es, "Español"), (crate::i18n::Lang::Ru, "Русский")]
                {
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
            ui.separator();
            ui.label(t(app.lang, "prefs.edge_style"));
            ui.horizontal(|ui| {
                for (style, key) in
                    [(crate::canvas_draw::EdgeStyle::Curved, "edge.curved"), (crate::canvas_draw::EdgeStyle::Orthogonal, "edge.orthogonal")]
                {
                    if ui.selectable_label(app.edge_style == style, t(app.lang, key)).clicked() {
                        app.edge_style = style;
                        let mut prefs = crate::i18n::load_prefs();
                        prefs.edge_style = style;
                        crate::i18n::save_prefs(&prefs);
                    }
                }
            });
        });
    app.show_preferences = open;
}
pub fn render_pending_action(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if let Some(action) = app.pending_action.clone() {
        egui::Window::new(t(app.lang, "modal.unsaved_title"))
            .order(egui::Order::Foreground)
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(t(app.lang, "modal.unsaved_body"));
                ui.horizontal(|ui| {
                    if ui.button(t(app.lang, "modal.save")).clicked() && app.save_current_project() {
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
            i.events.retain(|event| !matches!(event, egui::Event::Key { key: egui::Key::Backspace | egui::Key::Delete, .. }));
        });
    }
    active
}
pub fn render_properties(app: &mut LoreCraftApp, ui: &mut egui::Ui) {
    if app.screen != Screen::Editor {
        ui.heading(t(app.lang, "props.title"));
        ui.separator();
        ui.label(t(app.lang, "props.no_document"));
        ui.label(egui::RichText::new(t(app.lang, "props.create_open")).small().color(theme::palette(ui.ctx()).muted));
        return;
    }
    ui.heading(t(app.lang, "props.title"));
    ui.separator();
    if app.left_tab == crate::app::LeftTab::Characters {
        crate::characters_ui::render_inspector(app, ui);
        return;
    }
    let mut material_pick_id: Option<u64> = None;
    let mut material_open_id: Option<u64> = None;
    let mut drawing_edit_request: Option<u64> = None;
    let mut audio_toggle_id: Option<u64> = None;
    let mut audio_stop_id: Option<u64> = None;
    let playing_audio_id = app.audio.is_playing().map(|(id, _)| id);
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let active_id = app.active_id;
        let characters = app.project.characters.clone();
        let redirect_nodes: Vec<_> = app.project.nodes.iter().filter(|node| node.kind.is_spine()).map(|node| (node.id, node.title.clone())).collect();
        let jump_nodes: Vec<_> = app.project.nodes.iter().map(|node| (node.id, node.title.clone())).collect();
        if let Some(id) = active_id {
            render_primary_option_picker(app, ui, id);
            if app.project.node(id).is_some_and(|node| node.kind == NodeKind::TitlePage) {
                ui.label(t(app.lang, "workspace.profile"));
                egui::ComboBox::from_id_salt("workspace_profile_combo")
                    .width(180.0)
                    .selected_text(profile_label(app.project.profile, app.lang))
                    .show_ui(ui, |ui| {
                        for profile in [WorkspaceProfile::Game, WorkspaceProfile::Screenplay, WorkspaceProfile::Novel] {
                            ui.selectable_value(&mut app.project.profile, profile, profile_label(profile, app.lang));
                        }
                    });
            }
            if let Some(node) = app.project.node_mut(id) {
                if node.kind == NodeKind::TitlePage {
                    let meta = node.title_page.get_or_insert_with(Default::default);
                    for (label, value) in [
                        ("title_page.title", &mut meta.title),
                        ("title_page.author", &mut meta.author),
                        ("title_page.draft_date", &mut meta.draft_date),
                        ("title_page.contact", &mut meta.contact),
                    ] {
                        ui.label(t(app.lang, label));
                        let edit_id = egui::Id::new(("inspector_title_page", id, label));
                        handle_delete_next_word(ui, edit_id, value);
                        ui.add(egui::TextEdit::singleline(value).id(edit_id));
                    }
                    ui.label(t(app.lang, "title_page.logline"));
                    let logline_id = egui::Id::new(("inspector_logline", id));
                    handle_delete_next_word(ui, logline_id, &mut meta.logline);
                    ui.add(egui::TextEdit::multiline(&mut meta.logline).id(logline_id).desired_rows(4));
                    node.sync_title_page_title(t(app.lang, "node.title_page"));
                } else {
                    if node.kind == NodeKind::State {
                        ui.label(t(app.lang, "state.title"));
                        let mut remove = None;
                        for (index, change) in node.state_changes.iter_mut().enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                egui::ComboBox::from_id_salt(("state_character", id, index))
                                    .selected_text(
                                        characters
                                            .iter()
                                            .find(|character| character.id == change.character_id)
                                            .map(|character| character.name.to_uppercase())
                                            .unwrap_or_else(|| "—".to_string()),
                                    )
                                    .show_ui(ui, |ui| {
                                        for character in &characters {
                                            ui.selectable_value(&mut change.character_id, character.id, character.name.to_uppercase());
                                        }
                                    });
                                let key_id = egui::Id::new(("inspector_state_key", id, index));
                                handle_delete_next_word(ui, key_id, &mut change.key);
                                ui.add(egui::TextEdit::singleline(&mut change.key).id(key_id));
                                egui::ComboBox::from_id_salt(("state_op", id, index))
                                    .selected_text(match change.op {
                                        crate::characters::StateOp::Set => t(app.lang, "state.set"),
                                        crate::characters::StateOp::Add => t(app.lang, "state.add"),
                                    })
                                    .show_ui(ui, |ui| {
                                        ui.selectable_value(&mut change.op, crate::characters::StateOp::Set, t(app.lang, "state.set"));
                                        ui.selectable_value(&mut change.op, crate::characters::StateOp::Add, t(app.lang, "state.add"));
                                    });
                                let value_id = egui::Id::new(("inspector_state_value", id, index));
                                handle_delete_next_word(ui, value_id, &mut change.value);
                                ui.add(egui::TextEdit::singleline(&mut change.value).id(value_id));
                                if ui.small_button("×").clicked() {
                                    remove = Some(index);
                                }
                            });
                        }
                        if let Some(index) = remove {
                            node.state_changes.remove(index);
                        }
                        if ui.button(t(app.lang, "state.add_change")).clicked() {
                            node.state_changes.push(crate::characters::StateChange {
                                character_id: characters.first().map(|character| character.id).unwrap_or(0),
                                key: String::new(),
                                op: crate::characters::StateOp::Set,
                                value: String::new(),
                            });
                        }
                    }
                    ui.label(t(app.lang, "props.type"));
                    ui.horizontal(|ui| {
                        ui.colored_label(crate::theme::palette(ui.ctx()).node_color(node.kind), "●");
                        ui.label(crate::i18n::node_label(node.kind, app.lang));
                    });
                    ui.label(t(app.lang, "props.name"));
                    let title_id = egui::Id::new(("inspector_title", id));
                    handle_delete_next_word(ui, title_id, &mut node.title);
                    let title_response = ui.add(egui::TextEdit::singleline(&mut node.title).id(title_id));
                    if ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("inspector_title_focus")).unwrap_or(false)) {
                        title_response.request_focus();
                        ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("inspector_title_focus"), false));
                    }
                    if node.kind == NodeKind::Comment {
                        ui.label(t(app.lang, "props.comment_author"));
                        let mut author = node.comment_author.clone().unwrap_or_default();
                        let author_id = egui::Id::new(("inspector_comment_author", id));
                        let author_deleted = handle_delete_next_word(ui, author_id, &mut author);
                        if ui.add(egui::TextEdit::singleline(&mut author).id(author_id)).changed() || author_deleted {
                            node.comment_author = (!author.trim().is_empty()).then_some(author);
                        }
                        ui.label(t(app.lang, "props.comment_created_at"));
                        let mut created_at = node.comment_created_at.clone().unwrap_or_default();
                        let created_at_id = egui::Id::new(("inspector_comment_created_at", id));
                        let created_at_deleted = handle_delete_next_word(ui, created_at_id, &mut created_at);
                        if ui.add(egui::TextEdit::singleline(&mut created_at).id(created_at_id)).changed() || created_at_deleted {
                            node.comment_created_at = (!created_at.trim().is_empty()).then_some(created_at);
                        }
                    }
                    if node.kind == NodeKind::Material {
                        ui.label(t(app.lang, "props.material_kind"));
                        let inferred = node.material_path.as_deref().map(crate::graph::infer_material_kind).unwrap_or_default();
                        let mut kind = node.material_kind.unwrap_or(inferred);
                        let previous = kind;
                        egui::ComboBox::from_id_salt(("material_kind", id)).selected_text(material_kind_label(kind, app.lang)).show_ui(ui, |ui| {
                            for option in [
                                crate::graph::MaterialKind::Image,
                                crate::graph::MaterialKind::Audio,
                                crate::graph::MaterialKind::Storyboard,
                                crate::graph::MaterialKind::Other,
                            ] {
                                ui.selectable_value(&mut kind, option, material_kind_label(option, app.lang));
                            }
                        });
                        if kind != previous {
                            node.material_kind = Some(kind);
                        }
                        ui.label(t(app.lang, "props.material_path"));
                        let path_text = node.material_path.clone().unwrap_or_else(|| t(app.lang, "props.material_none").to_string());
                        ui.add(egui::Label::new(egui::RichText::new(path_text).small()).wrap());
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(t(app.lang, "props.material_pick")).clicked() {
                                material_pick_id = Some(id);
                            }
                            if ui.add_enabled(node.material_path.is_some(), egui::Button::new(t(app.lang, "props.material_open"))).clicked() {
                                material_open_id = Some(id);
                            }
                            if ui.add_enabled(node.material_path.is_some(), egui::Button::new(t(app.lang, "props.material_clear"))).clicked() {
                                node.material_path = None;
                                node.material_kind = None;
                                if playing_audio_id == Some(id) {
                                    audio_stop_id = Some(id);
                                }
                            }
                        });
                        if kind == crate::graph::MaterialKind::Audio {
                            let label = if playing_audio_id == Some(id) { t(app.lang, "audio.stop") } else { t(app.lang, "audio.play") };
                            if ui.add_enabled(node.material_path.is_some(), egui::Button::new(label)).clicked() {
                                audio_toggle_id = Some(id);
                            }
                        }
                    }
                    if node.kind == NodeKind::Dialogue && ui.button(t(app.lang, "dialogue.open_editor")).clicked() {
                        app.focus_mode = true;
                        ui.ctx().request_repaint();
                    }
                    if node.kind == NodeKind::Drawing {
                        let stroke_count = node.drawing_strokes.len();
                        ui.label(format!("{}: {}", t(app.lang, "props.drawing_strokes"), stroke_count));
                        ui.horizontal_wrapped(|ui| {
                            if ui.button(t(app.lang, "props.drawing_edit")).clicked() {
                                drawing_edit_request = Some(id);
                            }
                            if ui.add_enabled(stroke_count > 0, egui::Button::new(t(app.lang, "props.drawing_clear"))).clicked() {
                                node.drawing_strokes.clear();
                            }
                        });
                    }
                    if node.kind == NodeKind::Jump {
                        ui.label(t(app.lang, "jump.target"));
                        let selected = node
                            .redirect_target
                            .and_then(|target| jump_nodes.iter().find(|(id, _)| *id == target))
                            .map(|(_, title)| title.as_str())
                            .unwrap_or_else(|| t(app.lang, "option.none"));
                        egui::ComboBox::from_id_salt(("jump_target", id)).selected_text(selected).show_ui(ui, |ui| {
                            ui.selectable_value(&mut node.redirect_target, None, t(app.lang, "option.none"));
                            for (target, title) in &jump_nodes {
                                if *target != id {
                                    ui.selectable_value(&mut node.redirect_target, Some(*target), title);
                                }
                            }
                        });
                    }
                    if node.kind == NodeKind::Option {
                        ui.label(t(app.lang, "option.mode"));
                        egui::ComboBox::from_id_salt(("option_mode", id))
                            .selected_text(match node.option_mode {
                                crate::graph::OptionMode::Merge => t(app.lang, "option.merge"),
                                crate::graph::OptionMode::Branch => t(app.lang, "option.branch"),
                            })
                            .show_ui(ui, |ui| {
                                ui.selectable_value(&mut node.option_mode, crate::graph::OptionMode::Merge, t(app.lang, "option.merge"));
                                ui.selectable_value(&mut node.option_mode, crate::graph::OptionMode::Branch, t(app.lang, "option.branch"));
                            });
                        ui.label(t(app.lang, "option.redirect"));
                        let selected = node
                            .redirect_target
                            .and_then(|target| redirect_nodes.iter().find(|(id, _)| *id == target))
                            .map(|(_, title)| title.as_str())
                            .unwrap_or_else(|| t(app.lang, "option.none"));
                        egui::ComboBox::from_id_salt(("option_redirect", id)).selected_text(selected).show_ui(ui, |ui| {
                            ui.selectable_value(&mut node.redirect_target, None, t(app.lang, "option.none"));
                            for (target, title) in &redirect_nodes {
                                ui.selectable_value(&mut node.redirect_target, Some(*target), title);
                            }
                        });
                    }
                    if matches!(node.kind, NodeKind::Scene | NodeKind::Quest | NodeKind::Choice) {
                        ui.label(t(app.lang, "location.label"));
                        let location_id = egui::Id::new(("inspector_location", id));
                        handle_delete_next_word(ui, location_id, &mut node.location);
                        ui.add(egui::TextEdit::singleline(&mut node.location).id(location_id).hint_text(t(app.lang, "location.hint")));
                    }
                    ui.add(egui::Slider::new(&mut node.width, 160.0..=720.0).step_by(10.0).suffix(" px").text(t(app.lang, "props.width")));
                    if node.kind != NodeKind::Dialogue && node.kind != NodeKind::Drawing {
                        ui.label(t(app.lang, "node.content_hint"));
                        egui::ScrollArea::vertical().max_height(180.0).show(ui, |ui| {
                            let content_id = egui::Id::new(("inspector_content_edit", id));
                            handle_delete_next_word(ui, content_id, &mut node.content);
                            ui.add(egui::TextEdit::multiline(&mut node.content).id(content_id).desired_rows(6).desired_width(ui.available_width()));
                        });
                    }
                    ui.separator();
                    ui.label(t(app.lang, "props.components"));
                    ui.horizontal(|ui| {
                        for (key, field, hidden) in [
                            ("comp.lore", &mut node.lore_note, &mut node.lore_hidden),
                            ("comp.gameplay", &mut node.gameplay_note, &mut node.gameplay_hidden),
                            ("comp.reference", &mut node.reference_note, &mut node.reference_hidden),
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
                        ("comp.lore", "comp.hint_lore", &mut node.lore_note, lore_active),
                        ("comp.gameplay", "comp.hint_gameplay", &mut node.gameplay_note, gameplay_active),
                        ("comp.reference", "comp.hint_reference", &mut node.reference_note, reference_active),
                    ] {
                        if active {
                            if let Some(text) = field {
                                let component_id = egui::Id::new(("inspector_component_text", id, key));
                                egui::CollapsingHeader::new(t(app.lang, key)).id_salt(("inspector_component", key, id)).default_open(true).show(
                                    ui,
                                    |ui| {
                                        handle_delete_next_word(ui, component_id, text);
                                        ui.add(
                                            egui::TextEdit::multiline(text)
                                                .id(component_id)
                                                .desired_rows(3)
                                                .hint_text(t(app.lang, hint))
                                                .desired_width(ui.available_width()),
                                        );
                                    },
                                );
                            }
                        }
                    }
                }
            }
        }
        if let Some(id) = drawing_edit_request {
            app.start_drawing_edit(id);
        }
        if let Some(id) = material_pick_id {
            app.pick_material_file(id);
        }
        if let Some(id) = material_open_id {
            app.open_material_externally(id);
        }
        if let Some(id) = audio_toggle_id {
            app.toggle_material_audio(id);
        }
        if audio_stop_id.is_some() {
            app.stop_audio();
        }
        let (words, minutes) = app.word_count_and_read_time();
        ui.label(format!("{}: {}  |  {}: ~{} {}", t(app.lang, "props.words"), words, t(app.lang, "props.read"), minutes, t(app.lang, "props.min")));
        if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(t(app.lang, "props.skeleton"))).clicked() {
            let lang = app.lang;
            if let Some(node) = app.active_node_mut() {
                let kind = node.kind;
                templates::insert_skeleton_for(kind, &mut node.content, lang);
            }
        }
        ui.add_space(4.0);
        if app.sprint.is_active() {
            let (m, s) = app.sprint.remaining_mm_ss();
            if ui
                .add_sized([ui.available_width(), 26.0], egui::Button::new(format!("{} ({:02}:{:02})", t(app.lang, "props.sprint_stop"), m, s)))
                .clicked()
            {
                app.sprint.stop();
            }
            ui.colored_label(theme::palette(ui.ctx()).accent, t(app.lang, "props.sprint_lock"));
        } else if ui.add_sized([ui.available_width(), 26.0], egui::Button::new(t(app.lang, "props.sprint_start"))).clicked() {
            app.sprint.start();
        }
    });
}

fn render_primary_option_picker(app: &mut LoreCraftApp, ui: &mut egui::Ui, selected_id: u64) {
    let Some(choice_id) = app.project.node(selected_id).and_then(|node| match node.kind {
        NodeKind::Choice => Some(selected_id),
        NodeKind::Option => {
            app.project.parent_of(selected_id).filter(|parent_id| app.project.node(*parent_id).is_some_and(|parent| parent.kind == NodeKind::Choice))
        }
        _ => None,
    }) else {
        return;
    };
    let Some(choice) = app.project.node(choice_id) else {
        return;
    };
    let options: Vec<(u64, String)> = choice
        .outputs
        .iter()
        .filter_map(|port| port.target)
        .filter_map(|option_id| app.project.node(option_id).map(|option| (option_id, option.title.clone())))
        .collect();
    if options.is_empty() {
        return;
    }
    let current_primary = choice.primary_option_id;
    let lang = app.lang;
    let palette = theme::palette(ui.ctx());
    ui.separator();
    ui.label(egui::RichText::new(t(lang, "effects.primary_option")).small().color(palette.muted));
    let selected_text = current_primary
        .and_then(|id| options.iter().find(|(option_id, _)| *option_id == id).map(|(_, title)| title.clone()))
        .filter(|title| !title.trim().is_empty())
        .unwrap_or_else(|| t(lang, "effects.primary_option_auto").to_string());
    let mut next_primary = current_primary;
    egui::ComboBox::from_id_salt(("inspector_primary_option", choice_id)).width(180.0).selected_text(selected_text).show_ui(ui, |ui| {
        if ui.selectable_label(next_primary.is_none(), t(lang, "effects.primary_option_auto")).clicked() {
            next_primary = None;
        }
        for (index, (option_id, title)) in options.iter().enumerate() {
            let label =
                if title.trim().is_empty() { format!("{} {}", crate::i18n::node_label(NodeKind::Option, lang), index + 1) } else { title.clone() };
            if ui.selectable_label(next_primary == Some(*option_id), label).clicked() {
                next_primary = Some(*option_id);
            }
        }
    });
    if next_primary != current_primary {
        if let Some(choice) = app.project.node_mut(choice_id) {
            choice.primary_option_id = next_primary;
        }
        app.canvas.invalidate_layout();
    }
    ui.add_space(4.0);
}

fn material_kind_label(kind: crate::graph::MaterialKind, lang: crate::i18n::Lang) -> &'static str {
    let key = match kind {
        crate::graph::MaterialKind::Image => "material.kind_image",
        crate::graph::MaterialKind::Audio => "material.kind_audio",
        crate::graph::MaterialKind::Storyboard => "material.kind_storyboard",
        crate::graph::MaterialKind::Other => "material.kind_other",
    };
    t(lang, key)
}

fn profile_label(profile: WorkspaceProfile, lang: crate::i18n::Lang) -> &'static str {
    match profile {
        WorkspaceProfile::Game => t(lang, "create_new_project.game"),
        WorkspaceProfile::Screenplay => t(lang, "create_new_project.screenplay"),
        WorkspaceProfile::Novel => t(lang, "create_new_project.novel"),
    }
}

pub fn render_new_project_dialog(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.show_new_project_dialog {
        return;
    }
    let mut open = app.show_new_project_dialog;
    let mut profile = app.new_project_profile;
    let mut title = app.new_project_title.clone();
    let mut author = app.new_project_author.clone();
    let lang = app.lang;
    let mut create_requested = false;
    let mut cancel_requested = false;
    egui::Window::new(t(lang, "create_new_project.title"))
        .id(egui::Id::new("create_new_project_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .min_width(360.0)
        .max_width(360.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(t(lang, "workspace.profile")).strong());
                ui.horizontal(|ui| {
                    let game_selected = profile == WorkspaceProfile::Game;
                    if ui.selectable_label(game_selected, t(lang, "create_new_project.game")).clicked() {
                        profile = WorkspaceProfile::Game;
                    }
                    let screenplay_selected = profile == WorkspaceProfile::Screenplay;
                    if ui.selectable_label(screenplay_selected, t(lang, "create_new_project.screenplay")).clicked() {
                        profile = WorkspaceProfile::Screenplay;
                    }
                    let novel_selected = profile == WorkspaceProfile::Novel;
                    if ui.selectable_label(novel_selected, t(lang, "create_new_project.novel")).clicked() {
                        profile = WorkspaceProfile::Novel;
                    }
                });
                ui.add_space(8.0);
                ui.label(t(lang, "create_new_project.title_label"));
                ui.add(egui::TextEdit::singleline(&mut title).id(egui::Id::new("new_project_title")));
                ui.label(t(lang, "create_new_project.author"));
                ui.add(egui::TextEdit::singleline(&mut author).id(egui::Id::new("new_project_author")));
                ui.add_space(16.0);
                ui.horizontal(|ui| {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button(t(lang, "create_new_project.create")).clicked() {
                            create_requested = true;
                        }
                        ui.add_space(8.0);
                        if ui.button(t(lang, "modal.cancel")).clicked() {
                            cancel_requested = true;
                        }
                    });
                });
            });
        });
    if cancel_requested {
        open = false;
    }
    let title_arg = title.trim().to_string();
    let author_arg = author.trim().to_string();
    app.show_new_project_dialog = open;
    app.new_project_profile = profile;
    app.new_project_title = title;
    app.new_project_author = author;
    if create_requested {
        app.create_new_project_with_profile(profile, &title_arg, &author_arg);
        app.show_new_project_dialog = false;
    }
}

pub fn render_external_change(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.external_change_pending {
        return;
    }
    let lang = app.lang;
    let palette = theme::palette(ctx);
    egui::Window::new(t(lang, "external_change.title"))
        .id(egui::Id::new("external_change_modal"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .show(ctx, |ui| {
            ui.set_width(360.0);
            egui::Frame::new()
                .fill(palette.panel)
                .stroke(egui::Stroke::new(1.0_f32, palette.border))
                .corner_radius(egui::CornerRadius::same(6))
                .inner_margin(egui::Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    ui.label(egui::RichText::new(t(lang, "external_change.body")).color(palette.text));
                    ui.add_space(10.0);
                    ui.horizontal(|ui| {
                        if ui.button(t(lang, "external_change.reload")).clicked() {
                            app.reload_external_change();
                        }
                        ui.add_space(4.0);
                        if ui.button(t(lang, "external_change.overwrite")).clicked() {
                            app.overwrite_external_change();
                        }
                        ui.add_space(4.0);
                        if ui.button(t(lang, "modal.cancel")).clicked() {
                            app.external_change_pending = false;
                            app.last_file_check = std::time::Instant::now();
                        }
                    });
                });
        });
}

pub fn render_create_node(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.create_node_open {
        return;
    }
    let mut open = app.create_node_open;
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        open = false;
    }
    let source = app.active_id.or_else(|| app.project.nodes.first().map(|n| n.id));
    let mut selected = None;
    let mut cancelled = false;
    egui::Window::new(t(app.lang, "create.title"))
        .id(egui::Id::new("create_node_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .min_width(380.0)
        .max_width(380.0)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            let profile = app.project.profile;
            let source_kind = source.and_then(|id| app.project.node(id)).map(|node| node.kind);
            let choice_source = source_kind == Some(NodeKind::Choice);
            let spine = [
                (NodeKind::Chapter, "create.chapter"),
                (NodeKind::Scene, "create.scene"),
                (NodeKind::Choice, "create.choice"),
                (NodeKind::Dialogue, "create.spoken_line"),
                (NodeKind::State, "create.state"),
                (NodeKind::End, "create.end"),
                (NodeKind::Jump, "create.jump"),
            ];
            let mut branches = vec![(NodeKind::Quest, "create.quest"), (NodeKind::Todo, "create.todo")];
            if choice_source {
                branches.push((NodeKind::Option, "create.option"));
            }
            let attached = [(NodeKind::Comment, "create.comment"), (NodeKind::Material, "create.material"), (NodeKind::Drawing, "create.drawing")];
            for (group_key, nodes) in [
                ("create.group_spine", spine.as_slice()),
                ("create.group_branch", branches.as_slice()),
                ("create.group_attached", attached.as_slice()),
            ] {
                let visible: Vec<_> =
                    nodes.iter().copied().filter(|(kind, _)| crate::app_projects::creation_kind_allowed(profile, source_kind, *kind)).collect();
                if visible.is_empty() {
                    continue;
                }
                ui.add_space(4.0);
                ui.label(egui::RichText::new(t(app.lang, group_key)).strong().color(theme::palette(ui.ctx()).accent));
                for (kind, key) in visible {
                    egui::Frame::group(ui.style()).show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        let palette = theme::palette(ui.ctx());
                        ui.horizontal(|ui| {
                            ui.colored_label(palette.node_color(kind), "●");
                            ui.vertical(|ui| {
                                let title = egui::RichText::new(crate::i18n::node_label(kind, app.lang)).strong().color(palette.text);
                                if ui.button(title).clicked() {
                                    selected = Some(kind);
                                }
                                ui.label(egui::RichText::new(t(app.lang, key)).small().color(palette.muted));
                            });
                        });
                    });
                }
            }
            if ui.button(t(app.lang, "modal.cancel")).clicked() {
                cancelled = true;
            }
        });
    if let (Some(kind), Some(src)) = (selected, source) {
        if let Some(id) = app.add_branch(src, kind) {
            app.select_and_center(id);
        }
        open = false;
    }
    if cancelled {
        open = false;
    }
    app.create_node_open = open;
}

#[cfg(test)]
mod tests {
    use crate::text_nav::delete_word_forward;

    #[test]
    fn deletes_next_word_in_english_sentence() {
        let text = String::from("The quick brown fox");
        let (text, cursor) = delete_word_forward(&text, 3);
        assert_eq!(text, "The brown fox");
        assert_eq!(cursor, 3);
    }

    #[test]
    fn deletes_next_word_in_cyrillic_sentence() {
        let text = String::from("Быстрая коричневая лиса прыгает");
        let (text, cursor) = delete_word_forward(&text, 7);
        assert_eq!(text, "Быстрая лиса прыгает");
        assert_eq!(cursor, 7);
    }

    #[test]
    fn deletes_leading_spaces_before_next_word_without_wiping_line() {
        let text = String::from("one   two three");
        let (text, cursor) = delete_word_forward(&text, 3);
        assert_eq!(text, "one three");
        assert_eq!(cursor, 3);
    }

    #[test]
    fn deletes_only_punctuation_run() {
        let text = String::from("Hello, world!");
        let (text, cursor) = delete_word_forward(&text, 5);
        assert_eq!(text, "Hello world!");
        assert_eq!(cursor, 5);

        let text = String::from("Wow!!! Nice");
        let (text, cursor) = delete_word_forward(&text, 3);
        assert_eq!(text, "Wow Nice");
        assert_eq!(cursor, 3);
    }

    #[test]
    fn deletes_from_mid_word_to_word_boundary() {
        let text = String::from("Быстрая коричневая лиса");
        let (text, cursor) = delete_word_forward(&text, 2);
        assert_eq!(text, "Бы коричневая лиса");
        assert_eq!(cursor, 2);
    }

    #[test]
    fn cursor_at_end_is_noop() {
        let text = String::from("Конец");
        let (text, cursor) = delete_word_forward(&text, 5);
        assert_eq!(text, "Конец");
        assert_eq!(cursor, 5);
    }
}
