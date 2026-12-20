use crate::app::FocusMode;
use crate::characters::Character;
use crate::graph::{DialogueLine, GraphNode, LoreCraftProject, NodeKind};
use crate::history::HistoryState;
use crate::i18n::{t, Lang};
use crate::theme;
use crate::timer::SprintTimer;
use eframe::egui;

#[derive(Default)]
pub struct FocusOutput {
    pub exit: bool,
    pub toggle_sprint: bool,
    pub insert_skeleton: bool,
}

pub struct FocusState<'a> {
    pub sprint: &'a mut SprintTimer,
    pub view_mode: &'a mut FocusMode,
    pub history: &'a mut HistoryState,
    pub words: usize,
    pub minutes: usize,
}

pub fn show(ui: &mut egui::Ui, project: &mut LoreCraftProject, active_id: &mut Option<u64>, lang: Lang, state: FocusState) -> FocusOutput {
    let mut out = FocusOutput::default();
    let FocusState { sprint, view_mode, history, words, minutes } = state;

    let Some(active) = *active_id else {
        out.exit = true;
        return out;
    };
    let Some(kind) = project.node(active).map(|node| node.kind) else {
        out.exit = true;
        return out;
    };
    let active_title = project.node(active).map(|node| node.title.clone()).unwrap_or_default();

    // Centered reading column.
    let available_height = ui.available_height();
    let total_margin = 32.0;
    let max_width = (ui.available_width() - total_margin).min(760.0);
    let width = if matches!(kind, NodeKind::Dialogue | NodeKind::Drawing) || *view_mode == FocusMode::Flow {
        (ui.available_width() - total_margin).max(0.0)
    } else {
        max_width.max(600.0)
    };

    ui.add_space(total_margin);
    ui.vertical_centered(|ui| {
        ui.allocate_ui(egui::vec2(width, available_height), |ui| {
            // Header.
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::i18n::node_label(kind, lang)).color(crate::theme::palette(ui.ctx()).node_color(kind)));
                ui.label(egui::RichText::new(&active_title).strong());
                ui.separator();
                ui.selectable_value(view_mode, FocusMode::Single, t(lang, "focus.mode.single"));
                ui.selectable_value(view_mode, FocusMode::Flow, t(lang, "focus.mode.flow"));
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    if !matches!(kind, NodeKind::Dialogue | NodeKind::Drawing) && ui.button(t(lang, "props.skeleton")).clicked() {
                        out.insert_skeleton = true;
                    }
                });
                if sprint.is_active() {
                    let (m, s) = sprint.remaining_mm_ss();
                    if ui.button(format!("{} ({:02}:{:02})", t(lang, "focus.stop"), m, s)).clicked() {
                        out.toggle_sprint = true;
                    }
                } else if ui.button(t(lang, "focus.sprint")).clicked() {
                    out.toggle_sprint = true;
                }
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    if ui.button(t(lang, "focus.exit")).clicked() {
                        out.exit = true;
                    }
                });
            });

            // Statistics.
            ui.add_space(4.0);
            let sprint_status = if sprint.is_active() {
                egui::RichText::new(t(lang, "props.sprint_lock")).color(theme::palette(ui.ctx()).accent)
            } else {
                egui::RichText::new(format!(
                    "{}: {}  |  {}: ~{} {}",
                    t(lang, "props.words"),
                    words,
                    t(lang, "props.read"),
                    minutes,
                    t(lang, "props.min")
                ))
            };
            ui.label(sprint_status);

            ui.add_space(4.0);
            if *view_mode == FocusMode::Flow {
                let mut flow_ids = project.flow_sequence(active);
                if flow_ids.is_empty() || kind == NodeKind::Drawing {
                    if let Some(parent) = project.parent_of(active) {
                        let from_parent = project.flow_sequence(parent);
                        if !from_parent.is_empty() {
                            flow_ids = from_parent;
                        }
                    }
                }
                if flow_ids.is_empty() {
                    if kind == NodeKind::Drawing {
                        ui.label(t(lang, "drawing.use_canvas"));
                    } else if let Some(node) = project.node_mut(active) {
                        single_editor(ui, node, lang);
                    }
                } else {
                    if kind == NodeKind::Drawing {
                        ui.label(t(lang, "drawing.use_canvas"));
                        ui.separator();
                    }
                    let mut commit = false;
                    let mut selected = None;
                    egui::ScrollArea::vertical().id_salt("focus_flow_scroll").show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for id in flow_ids {
                            let Some(node_kind) = project.node(id).map(|node| node.kind) else {
                                continue;
                            };
                            ui.push_id(("focus_flow_node", id), |ui| {
                                let palette = theme::palette(ui.ctx());
                                ui.horizontal(|ui| {
                                    let label =
                                        egui::RichText::new(crate::i18n::node_label(node_kind, lang)).color(palette.node_color(node_kind)).strong();
                                    if ui.add(egui::Button::new(label).frame(false)).clicked() {
                                        selected = Some(id);
                                    }
                                    if id == active {
                                        ui.label(egui::RichText::new("•").color(palette.accent));
                                    }
                                });
                                if let Some(node) = project.node_mut(id) {
                                    let title_id = egui::Id::new(("focus_flow_title", id));
                                    let title_response = ui.add(
                                        egui::TextEdit::singleline(&mut node.title)
                                            .id(title_id)
                                            .desired_width(f32::INFINITY)
                                            .hint_text(t(lang, "props.title")),
                                    );
                                    commit |= field_committed(ui, title_id, &title_response);
                                    ui.add_space(2.0);
                                    let content_id = egui::Id::new(("focus_flow_content", id));
                                    let deleted = crate::properties_ui::handle_delete_next_word(ui, content_id, &mut node.content);
                                    let content_response = ui.add(
                                        egui::TextEdit::multiline(&mut node.content)
                                            .id(content_id)
                                            .desired_width(f32::INFINITY)
                                            .desired_rows(8)
                                            .frame(false),
                                    );
                                    if deleted {
                                        ui.ctx().data_mut(|data| data.insert_temp(content_id, true));
                                    }
                                    let changed = field_committed(ui, content_id, &content_response) || (deleted && !content_response.has_focus());
                                    commit |= changed;
                                }
                                ui.separator();
                            });
                        }
                    });
                    if let Some(id) = selected {
                        *active_id = Some(id);
                    }
                    if commit {
                        history.record(project, *active_id);
                    }
                }
            } else if kind == NodeKind::Dialogue {
                let characters = project.characters.clone();
                if let Some(node) = project.node_mut(active) {
                    ui.add_enabled_ui(!sprint.is_active(), |ui| dialogue_editor(ui, node, &characters, lang));
                }
            } else if kind == NodeKind::Drawing {
                ui.label(t(lang, "drawing.use_canvas"));
            } else if let Some(node) = project.node_mut(active) {
                single_editor(ui, node, lang);
            }
        });
    });
    ui.add_space(total_margin);
    out
}

fn field_committed(ui: &egui::Ui, field_id: egui::Id, response: &egui::Response) -> bool {
    let mut dirty = ui.ctx().data(|data| data.get_temp::<bool>(field_id)).unwrap_or(false);
    if response.changed() {
        dirty = true;
        ui.ctx().data_mut(|data| data.insert_temp(field_id, true));
    }
    if response.lost_focus() && dirty {
        ui.ctx().data_mut(|data| data.remove_temp::<bool>(field_id));
        return true;
    }
    false
}

fn single_editor(ui: &mut egui::Ui, node: &mut GraphNode, _lang: Lang) {
    egui::ScrollArea::vertical().show(ui, |ui| {
        let content_id = egui::Id::new(("focus_content_edit", node.id));
        crate::properties_ui::handle_delete_next_word(ui, content_id, &mut node.content);
        ui.add(
            egui::TextEdit::multiline(&mut node.content)
                .id(content_id)
                .desired_width(f32::INFINITY)
                .desired_rows(24)
                .frame(false)
                .hint_text_font(egui::FontId::monospace(14.0)),
        );
    });
}

fn dialogue_editor(ui: &mut egui::Ui, node: &mut GraphNode, characters: &[Character], lang: Lang) {
    let mut lines: Vec<DialogueLine> = (0..node.dialogue_line_count()).filter_map(|i| node.dialogue_line(i).map(|line| line.into_owned())).collect();
    let selection_id = egui::Id::new(("dialogue_selection", node.id));
    let mut selected = ui.ctx().data(|data| data.get_temp::<usize>(selection_id)).filter(|&i| i < lines.len());
    let mut changed = false;
    ui.horizontal_top(|ui| {
        ui.allocate_ui_with_layout(egui::vec2(150.0, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(150.0);
            ui.strong(t(lang, "characters.title"));
            egui::ScrollArea::vertical().id_salt(("dialogue_characters", node.id)).show(ui, |ui| {
                for character in characters {
                    ui.horizontal(|ui| {
                        if ui.small_button("+").on_hover_text(t(lang, "dialogue.add_line")).clicked() {
                            lines.push(DialogueLine { speaker_id: Some(character.id), text: String::new() });
                            selected = Some(lines.len() - 1);
                            changed = true;
                        }
                        if ui
                            .selectable_label(
                                selected.and_then(|i| lines.get(i)).is_some_and(|line| line.speaker_id == Some(character.id)),
                                &character.name,
                            )
                            .clicked()
                        {
                            if let Some(line) = selected.and_then(|i| lines.get_mut(i)) {
                                line.speaker_id = Some(character.id);
                            } else {
                                lines.push(DialogueLine { speaker_id: Some(character.id), text: String::new() });
                                selected = Some(lines.len() - 1);
                            }
                            changed = true;
                        }
                    });
                }
            });
        });
    });
    ui.separator();
    ui.vertical(|ui| {
        if ui.button(t(lang, "dialogue.add_line")).clicked() {
            lines.push(DialogueLine::default());
            selected = Some(lines.len() - 1);
            changed = true;
        }
        let mut action = None;
        let line_count = lines.len();
        egui::ScrollArea::vertical().id_salt(("dialogue_lines", node.id)).show(ui, |ui| {
            for (index, line) in lines.iter_mut().enumerate() {
                ui.push_id((node.id, index), |ui| {
                    ui.horizontal(|ui| {
                        if ui.selectable_label(selected == Some(index), format!("{}", index + 1)).clicked() {
                            selected = Some(index);
                        }
                        let name = line
                            .speaker_id
                            .and_then(|id| characters.iter().find(|c| c.id == id))
                            .map(|c| c.name.as_str())
                            .unwrap_or_else(|| t(lang, "option.none"));
                        egui::ComboBox::from_id_salt("speaker").selected_text(name).show_ui(ui, |ui| {
                            changed |= ui.selectable_value(&mut line.speaker_id, None, t(lang, "option.none")).changed();
                            for character in characters {
                                changed |= ui.selectable_value(&mut line.speaker_id, Some(character.id), &character.name).changed();
                            }
                        });
                        if ui.add_enabled(index > 0, egui::Button::new("↑")).on_hover_text(t(lang, "dialogue.move_up")).clicked() {
                            action = Some((index, Some(index.saturating_sub(1))));
                        }
                        if ui.add_enabled(index + 1 < line_count, egui::Button::new("↓")).on_hover_text(t(lang, "dialogue.move_down")).clicked() {
                            action = Some((index, Some(index + 1)));
                        }
                        if ui.button("×").on_hover_text(t(lang, "dialogue.delete_line")).clicked() {
                            action = Some((index, None));
                        }
                    });
                    let line_id = egui::Id::new(("focus_dialogue_line", node.id, index));
                    let deleted = crate::properties_ui::handle_delete_next_word(ui, line_id, &mut line.text);
                    let editor = ui.add(egui::TextEdit::multiline(&mut line.text).id(line_id).desired_width(f32::INFINITY).desired_rows(2));
                    changed |= deleted || editor.changed();
                    if editor.has_focus() {
                        selected = Some(index);
                    }
                    ui.separator();
                });
            }
        });
        if let Some((from, to)) = action {
            if from < lines.len() {
                if let Some(to) = to.filter(|&to| to < lines.len()) {
                    lines.swap(from, to);
                    selected = Some(to);
                } else if to.is_none() {
                    lines.remove(from);
                    selected = None;
                }
                changed = true;
            }
        }
    });
    if changed {
        node.prepare_dialogue_edit();
        node.dialogue_lines = lines;
    }
}
