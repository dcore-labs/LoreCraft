use crate::app::FocusMode;
use crate::characters::Character;
use crate::graph::{DialogueLine, GraphNode, LoreCraftProject, NodeKind};
use crate::history::HistoryState;
use crate::i18n::{t, Lang};
use crate::theme;
use crate::timer::SprintTimer;
use eframe::egui;

const SCRIPT_ERROR_ID: &str = "focus_script_error";

#[derive(Default)]
pub struct FocusOutput {
    pub exit: bool,
    pub toggle_sprint: bool,
    pub insert_skeleton: bool,
    pub script_error: Option<lorecraft_core::script::ScriptValidationError>,
}

pub struct FocusState<'a> {
    pub sprint: &'a mut SprintTimer,
    pub view_mode: &'a mut FocusMode,
    pub history: &'a mut HistoryState,
    pub words: usize,
    pub minutes: usize,
}

pub fn show(ui: &mut egui::Ui, project: &mut LoreCraftProject, active_id: &mut Option<u64>, lang: Lang, state: FocusState) -> FocusOutput {
    let FocusState { sprint, view_mode, history, words, minutes } = state;
    let _ = minutes;
    let estimated_reading_time = if words == 0 { 0 } else { (words as f32 / 200.0).ceil() as usize };
    let active_title = active_id.and_then(|id| project.node(id)).map(|node| node.title.clone()).unwrap_or_default();

    if *view_mode == FocusMode::Script {
        let kind = active_id.and_then(|id| project.node(id)).map(|node| node.kind).unwrap_or(NodeKind::Scene);
        let mut out = FocusOutput::default();
        let error_id = egui::Id::new(SCRIPT_ERROR_ID);
        let mut script_error = ui.ctx().data(|data| data.get_temp::<Option<lorecraft_core::script::ScriptValidationError>>(error_id)).unwrap_or(None);
        // Always render the mode header FIRST so Single | Flow | Script and the exit button are
        // never hidden or overlapped by script_ui's toolbar.
        FocusCtx::header(ui, lang, view_mode, sprint, &mut out, kind, &active_title);
        ui.add_space(4.0);
        if *view_mode != FocusMode::Script {
            let text = project.script_text.clone().unwrap_or_default();
            match lorecraft_core::script::validate_script_text(&text) {
                Ok(()) => {
                    ui.ctx().data_mut(|data| data.remove_temp::<Option<lorecraft_core::script::ScriptValidationError>>(error_id));
                    out.script_error = None;
                    return out;
                }
                Err(error) => {
                    *view_mode = FocusMode::Script;
                    script_error = Some(error.clone());
                    out.script_error = Some(error);
                }
            }
        }
        let mut ctx = FocusCtx { project, active_id, lang, sprint, view_mode, history, words, out };
        ctx.show_script(ui, kind, &mut script_error);
        return ctx.out;
    }

    let Some(active) = *active_id else {
        return FocusOutput { exit: true, ..Default::default() };
    };
    let Some(kind) = project.node(active).map(|node| node.kind) else {
        return FocusOutput { exit: true, ..Default::default() };
    };

    let mut ctx = FocusCtx { project, active_id, lang, sprint, view_mode, history, words, out: FocusOutput::default() };
    if *ctx.view_mode == FocusMode::Flow {
        ctx.show_flow(ui, active, kind, &active_title, estimated_reading_time);
    } else {
        ctx.show_single(ui, active, kind, &active_title, estimated_reading_time);
    }
    ctx.out
}

struct FocusCtx<'a> {
    project: &'a mut LoreCraftProject,
    active_id: &'a mut Option<u64>,
    lang: Lang,
    sprint: &'a mut SprintTimer,
    view_mode: &'a mut FocusMode,
    history: &'a mut HistoryState,
    words: usize,
    out: FocusOutput,
}

impl FocusCtx<'_> {
    fn header(
        ui: &mut egui::Ui,
        lang: Lang,
        view_mode: &mut FocusMode,
        sprint: &mut SprintTimer,
        out: &mut FocusOutput,
        kind: NodeKind,
        active_title: &str,
    ) {
        let palette = theme::palette(ui.ctx());
        let flow = *view_mode == FocusMode::Flow;
        let script = *view_mode == FocusMode::Script;
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_height(28.0);
            if !flow && !script {
                ui.label(egui::RichText::new(crate::i18n::node_label(kind, lang)).small().color(palette.muted));
                // Always show title label for consistent vertical layout across node kinds
                let display_title = if active_title.trim().is_empty() { t(lang, "node_kind.title_page") } else { active_title };
                ui.label(egui::RichText::new(display_title).strong().color(palette.text));
                ui.separator();
            }
            ui.selectable_value(view_mode, FocusMode::Single, t(lang, "focus.mode.single"));
            ui.selectable_value(view_mode, FocusMode::Flow, t(lang, "focus.mode.flow"));
            ui.selectable_value(view_mode, FocusMode::Script, t(lang, "focus.mode.script"));
            if !flow && !script {
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    if !matches!(kind, NodeKind::Dialogue | NodeKind::Drawing | NodeKind::TitlePage) && ui.button(t(lang, "props.skeleton")).clicked()
                    {
                        out.insert_skeleton = true;
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    if ui.button(t(lang, "focus.exit")).clicked() {
                        out.exit = true;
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
            });
        });
    }

    fn stats(ui: &mut egui::Ui, lang: Lang, sprint: &mut SprintTimer, words: usize, estimated_reading_time: usize) {
        let palette = theme::palette(ui.ctx());
        let text = if sprint.is_active() {
            egui::RichText::new(t(lang, "props.sprint_lock")).color(palette.accent)
        } else {
            egui::RichText::new(format!(
                "{}: {}  |  {}: ~{} {}",
                t(lang, "props.words"),
                words,
                t(lang, "props.read"),
                estimated_reading_time,
                t(lang, "props.min")
            ))
            .color(palette.muted)
        };
        ui.label(text);
    }

    fn show_script(&mut self, ui: &mut egui::Ui, _kind: NodeKind, script_error: &mut Option<lorecraft_core::script::ScriptValidationError>) {
        let lang = self.lang;
        let project = &mut *self.project;

        // Render script_ui strictly in the remaining space below the mode header.
        let remaining = ui.available_size();
        let mut script_text =
            project.script_text.clone().unwrap_or_else(|| lorecraft_core::export::generate_export_text(project, "fountain").unwrap_or_default());
        let changed = ui
            .allocate_ui_with_layout(remaining, egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_min_size(remaining);
                crate::script_ui::show(ui, &mut script_text, lang, script_error)
            })
            .inner;
        if changed {
            project.script_text = Some(script_text.clone());
        }
        // Only auto-clear the persisted banner once the script validates again. Never re-create a
        // dismissed error while staying in Script mode; errors are only populated on an invalid
        // attempt to leave Script mode (handled in `show`).
        if script_error.is_some() && lorecraft_core::script::validate_script_text(&script_text).is_ok() {
            *script_error = None;
        }
        let error_id = egui::Id::new(SCRIPT_ERROR_ID);
        ui.ctx().data_mut(|data| match script_error {
            Some(error) => {
                data.insert_temp(error_id, Some(error.clone()));
            }
            None => {
                data.remove_temp::<Option<lorecraft_core::script::ScriptValidationError>>(error_id);
            }
        });
        self.out.script_error = script_error.clone();
    }

    fn show_flow(&mut self, ui: &mut egui::Ui, active: u64, kind: NodeKind, active_title: &str, estimated_reading_time: usize) {
        const FLOW_TOP_PADDING: f32 = 14.0;
        let total_margin = 32.0;

        let lang = self.lang;
        let mut active = active;
        let mut kind = kind;
        let mut flow_ids = self.project.flow_sequence(active);
        if flow_ids.is_empty() || kind == NodeKind::Drawing {
            if let Some(parent) = self.project.parent_of(active) {
                let from_parent = self.project.flow_sequence(parent);
                if !from_parent.is_empty() {
                    flow_ids = from_parent;
                }
            }
        }
        ensure_title_page_in_flow(self.project, &mut flow_ids);
        let append_source =
            flow_ids.iter().rev().copied().find(|id| self.project.node(*id).is_some_and(|node| !node.kind.is_terminal() && !node.kind.is_attached()));
        let last_id = flow_ids.last().copied();
        let active_source = if kind == NodeKind::Drawing { last_id.unwrap_or(active) } else { active };

        let view_mode = &mut *self.view_mode;
        let sprint = &mut *self.sprint;
        let words = self.words;
        let out = &mut self.out;
        let project = &mut *self.project;
        let active_id = &mut *self.active_id;
        let sprint_active = sprint.is_active();
        let history = &mut *self.history;
        let palette = theme::palette(ui.ctx());
        let mut commit = false;
        let mut selected = None;
        let mut edit_dialogue = None;
        let mut append_request = None;
        let mut scroll_target = None;

        ui.add_space(FLOW_TOP_PADDING);
        let full_height = ui.available_height();
        ui.horizontal_top(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(FLOW_OUTLINE_WIDTH, full_height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(FLOW_OUTLINE_WIDTH);
                ui.set_min_height(full_height);
                if let Some(id) = flow_outline(ui, project, &flow_ids, active, lang) {
                    active = id;
                    *active_id = Some(id);
                    kind = project.node(id).map(|node| node.kind).unwrap_or(kind);
                    scroll_target = Some(id);
                }
            });
            let (border_rect, _) = ui.allocate_exact_size(egui::vec2(1.0, full_height), egui::Sense::hover());
            ui.painter().rect_filled(border_rect, 0.0, palette.border);

            ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), full_height), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.vertical_centered(|ui| {
                    let column_width = flow_column_width(ui);
                    ui.allocate_ui_with_layout(egui::vec2(column_width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_width(column_width);
                        Self::header(ui, lang, view_mode, sprint, out, kind, active_title);
                        ui.add_space(6.0);
                        Self::stats(ui, lang, sprint, words, estimated_reading_time);
                        ui.add_space(10.0);
                    });
                });
                let column_width = flow_column_width(ui);
                let scroll_height = (ui.available_height() - total_margin).max(120.0);
                egui::ScrollArea::vertical().id_salt("focus_flow_scroll").max_height(scroll_height).auto_shrink([false, false]).show(ui, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.allocate_ui_with_layout(egui::vec2(column_width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            ui.set_width(column_width);

                            if kind == NodeKind::Drawing {
                                let palette = theme::palette(ui.ctx());
                                ui.label(egui::RichText::new(t(lang, "drawing.use_canvas")).color(palette.muted));
                                ui.add_space(12.0);
                            }

                            if flow_ids.is_empty() {
                                if kind != NodeKind::Drawing && flow_node_block(ui, project, active, kind, lang, &mut commit, &mut edit_dialogue) {
                                    selected = Some(active);
                                }
                            } else {
                                for &id in &flow_ids {
                                    let Some(node_kind) = project.node(id).map(|node| node.kind) else {
                                        continue;
                                    };
                                    let response = ui
                                        .push_id(("focus_flow_node", id), |ui| {
                                            if flow_node_block(ui, project, id, node_kind, lang, &mut commit, &mut edit_dialogue) {
                                                selected = Some(id);
                                            }
                                        })
                                        .response;
                                    if scroll_target == Some(id) {
                                        response.scroll_to_me(Some(egui::Align::TOP));
                                    }
                                    ui.add_space(18.0);
                                }
                            }

                            if let Some(source) = append_source {
                                ui.add_space(4.0);
                                flow_append_buttons(ui, project, source, lang, sprint_active, false, &mut append_request);
                            } else if kind != NodeKind::Drawing {
                                flow_append_buttons(ui, project, active_source, lang, sprint_active, true, &mut append_request);
                            }
                        });
                    });
                });
            });
        });

        if let Some(id) = selected {
            *active_id = Some(id);
        }
        if let Some(id) = edit_dialogue {
            *active_id = Some(id);
            *view_mode = FocusMode::Single;
        }
        if commit {
            history.record(project, *active_id);
        }
        if let Some((source, new_kind, insert_after)) = append_request {
            if let Some(new_id) = create_flow_node(project, source, new_kind, lang, insert_after) {
                *active_id = Some(new_id);
                ui.ctx().memory_mut(|memory| memory.request_focus(egui::Id::new(("focus_flow_title", new_id))));
                history.record(project, Some(new_id));
            }
        }
        ui.add_space(total_margin);
    }

    fn show_single(&mut self, ui: &mut egui::Ui, active: u64, kind: NodeKind, active_title: &str, estimated_reading_time: usize) {
        let available_height = ui.available_height();
        let total_margin = 32.0;
        let max_width = (ui.available_width() - total_margin).min(760.0);
        let width = if matches!(kind, NodeKind::Dialogue | NodeKind::Drawing) {
            (ui.available_width() - total_margin).max(0.0)
        } else {
            max_width.max(600.0)
        };

        ui.add_space(total_margin);
        ui.vertical_centered(|ui| {
            ui.allocate_ui(egui::vec2(width, available_height), |ui| {
                Self::header(ui, self.lang, self.view_mode, self.sprint, &mut self.out, kind, active_title);
                ui.add_space(4.0);
                Self::stats(ui, self.lang, self.sprint, self.words, estimated_reading_time);
                ui.add_space(4.0);

                if kind == NodeKind::TitlePage {
                    let mut commit = false;
                    egui::ScrollArea::vertical().id_salt("focus_title_page_scroll").show(ui, |ui| {
                        if let Some(node) = self.project.node_mut(active) {
                            commit = title_page_editor(ui, node, self.lang);
                        }
                    });
                    if commit {
                        self.history.record(self.project, *self.active_id);
                    }
                } else if kind == NodeKind::Dialogue {
                    let characters = self.project.characters.clone();
                    let sprint_active = self.sprint.is_active();
                    if let Some(node) = self.project.node_mut(active) {
                        ui.add_enabled_ui(!sprint_active, |ui| dialogue_editor(ui, node, &characters, self.lang));
                    }
                } else if kind == NodeKind::Drawing {
                    let palette = theme::palette(ui.ctx());
                    ui.label(egui::RichText::new(t(self.lang, "drawing.use_canvas")).color(palette.muted));
                } else if let Some(node) = self.project.node_mut(active) {
                    single_editor(ui, node, self.lang);
                }
            });
        });
        ui.add_space(total_margin);
    }
}

const FLOW_OUTLINE_WIDTH: f32 = 210.0;

fn flow_outline(ui: &mut egui::Ui, project: &LoreCraftProject, flow_ids: &[u64], active: u64, lang: Lang) -> Option<u64> {
    let palette = theme::palette(ui.ctx());
    let mut clicked = None;
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        ui.label(egui::RichText::new(t(lang, "focus.mode.flow")).small().strong().color(palette.muted));
    });
    ui.add_space(4.0);
    egui::ScrollArea::vertical().id_salt("focus_flow_outline_scroll").auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 2.0;
        for &id in flow_ids {
            let Some(node) = project.node(id) else {
                continue;
            };
            let indent = match node.kind {
                NodeKind::TitlePage | NodeKind::Chapter => 0.0,
                NodeKind::Option => 24.0,
                _ => 12.0,
            };
            let (row_rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 24.0), egui::Sense::click());
            if id == active {
                ui.painter().rect_filled(row_rect, 4.0, palette.selected);
            } else if response.hovered() {
                ui.painter().rect_filled(row_rect, 4.0, palette.hover);
            }
            let dot_center = egui::pos2(row_rect.left() + 12.0 + indent, row_rect.center().y);
            ui.painter().circle_filled(dot_center, 3.0, palette.node_color(node.kind));
            let raw_title = if node.title.trim().is_empty() { crate::i18n::node_label(node.kind, lang).to_string() } else { node.title.clone() };
            let title = truncate_outline_title(&raw_title, 26);
            let text_rect =
                egui::Rect::from_min_max(egui::pos2(dot_center.x + 9.0, row_rect.top()), egui::pos2(row_rect.right() - 6.0, row_rect.bottom()));
            ui.painter().with_clip_rect(text_rect).text(
                text_rect.left_center(),
                egui::Align2::LEFT_CENTER,
                title,
                egui::FontId::proportional(13.0),
                palette.text,
            );
            if response.clicked() {
                clicked = Some(id);
            }
        }
        ui.add_space(40.0);
    });
    clicked
}

fn truncate_outline_title(title: &str, max_chars: usize) -> String {
    let mut chars = title.chars();
    let truncated: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}…", truncated.trim_end())
    } else {
        truncated
    }
}

fn flow_column_width(ui: &egui::Ui) -> f32 {
    let available = ui.available_width();
    (available - 64.0).clamp(240.0_f32.min(available), 760.0)
}

fn flow_node_block(
    ui: &mut egui::Ui,
    project: &mut LoreCraftProject,
    id: u64,
    node_kind: NodeKind,
    lang: Lang,
    commit: &mut bool,
    edit_dialogue: &mut Option<u64>,
) -> bool {
    let palette = theme::palette(ui.ctx());
    let mut selected = false;
    egui::Frame::new()
        .fill(palette.inset)
        .stroke(egui::Stroke::new(1.0_f32, palette.border))
        .corner_radius(egui::CornerRadius::same(8))
        .inner_margin(egui::Margin::symmetric(14, 12))
        .show(ui, |ui| {
            if node_kind == NodeKind::TitlePage {
                if let Some(node) = project.node_mut(id) {
                    *commit |= title_page_editor(ui, node, lang);
                }
                return;
            }

            let primary_option = if node_kind == NodeKind::Choice { choice_primary_title(project, id) } else { None };
            ui.horizontal_wrapped(|ui| {
                let label = egui::RichText::new(crate::i18n::node_label(node_kind, lang)).small().color(palette.muted);
                if ui.add(egui::Button::new(label).frame(false)).clicked() {
                    selected = true;
                }
                if let Some(title) = primary_option {
                    ui.label(egui::RichText::new(format!("{}: {}", t(lang, "focus.choice.primary"), title)).small().color(palette.muted));
                }
                if node_kind == NodeKind::Dialogue {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button(t(lang, "dialogue.edit")).clicked() {
                            *edit_dialogue = Some(id);
                        }
                    });
                }
            });
            ui.add_space(4.0);

            let characters = project.characters.clone();
            if let Some(node) = project.node_mut(id) {
                let title_id = egui::Id::new(("focus_flow_title", id));
                let title_response = ui.add(
                    egui::TextEdit::singleline(&mut node.title)
                        .id(title_id)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::new(20.0, egui::FontFamily::Proportional))
                        .text_color(palette.text)
                        .hint_text(egui::RichText::new(t(lang, "props.name")).color(palette.muted)),
                );
                *commit |= field_committed(ui, title_id, &title_response);
                ui.add_space(8.0);
                if node_kind == NodeKind::Dialogue {
                    let body_font = egui::FontId::monospace(16.0);
                    for index in 0..node.dialogue_line_count() {
                        if let Some(line) = node.dialogue_line(index) {
                            if let Some(character) =
                                line.speaker_id.and_then(|character_id| characters.iter().find(|character| character.id == character_id))
                            {
                                crate::node_ui::show_dialogue_speaker_header(
                                    ui,
                                    &character.name,
                                    &character.age,
                                    egui::Color32::from_rgb(character.color[0], character.color[1], character.color[2]),
                                    body_font.clone(),
                                );
                            } else {
                                crate::node_ui::show_dialogue_speaker_header(ui, t(lang, "dialogue.narrator"), "", palette.muted, body_font.clone());
                            }
                            ui.add(egui::Label::new(egui::RichText::new(&line.text).font(body_font.clone()).color(palette.text)).wrap());
                            ui.add_space(6.0);
                        }
                    }
                    return;
                }
                if node_kind == NodeKind::State {
                    *commit |= flow_state_editor(ui, node, &characters, lang, id);
                    ui.add_space(8.0);
                }
                let content_id = egui::Id::new(("focus_flow_content", id));
                let deleted = crate::properties_ui::handle_delete_next_word(ui, content_id, &mut node.content);
                let content_response = ui.add(
                    egui::TextEdit::multiline(&mut node.content)
                        .id(content_id)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .desired_rows(6)
                        .text_color(palette.text)
                        .hint_text(egui::RichText::new(t(lang, "node.content_hint")).color(palette.muted)),
                );
                if deleted {
                    ui.ctx().data_mut(|data| data.insert_temp(content_id, true));
                }
                let changed = field_committed(ui, content_id, &content_response) || (deleted && !content_response.has_focus());
                *commit |= changed;
            }
        });
    selected
}

fn flow_append_buttons(
    ui: &mut egui::Ui,
    project: &LoreCraftProject,
    source: u64,
    lang: Lang,
    sprint_active: bool,
    insert_after: bool,
    request: &mut Option<(u64, NodeKind, bool)>,
) {
    let Some(node) = project.node(source) else {
        return;
    };
    let can_append_scene = !node.kind.is_terminal() && !node.kind.is_attached();
    let can_append_dialogue = can_append_scene && node.kind != NodeKind::TitlePage;
    let can_append_chapter = can_append_scene && crate::app_projects::creation_kind_allowed(project.profile, Some(node.kind), NodeKind::Chapter);
    if !can_append_scene {
        return;
    }
    let palette = theme::palette(ui.ctx());
    ui.add_enabled_ui(!sprint_active, |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(8.0, 4.0);
            let scene_label = egui::RichText::new(t(lang, "props.add_scene")).small().color(palette.muted);
            if ui.add(egui::Button::new(scene_label).frame(false)).clicked() {
                *request = Some((source, NodeKind::Scene, insert_after));
            }
            if can_append_dialogue {
                let dialogue_label = egui::RichText::new(t(lang, "props.add_dialogue")).small().color(palette.muted);
                if ui.add(egui::Button::new(dialogue_label).frame(false)).clicked() {
                    *request = Some((source, NodeKind::Dialogue, insert_after));
                }
            }
            if can_append_chapter {
                let chapter_label = egui::RichText::new(t(lang, "props.add_chapter")).small().color(palette.muted);
                if ui.add(egui::Button::new(chapter_label).frame(false)).clicked() {
                    *request = Some((source, NodeKind::Chapter, insert_after));
                }
            }
        });
    });
}

fn ensure_title_page_in_flow(project: &LoreCraftProject, flow_ids: &mut Vec<u64>) {
    let Some(title_id) = project.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).map(|node| node.id) else {
        return;
    };
    if !flow_ids.is_empty() && flow_ids.first() != Some(&title_id) && !flow_ids.contains(&title_id) {
        flow_ids.insert(0, title_id);
    }
}

fn create_flow_node(project: &mut LoreCraftProject, source: u64, kind: NodeKind, lang: Lang, _insert_after: bool) -> Option<u64> {
    let parent = append_parent(project, source);
    let parent_kind = project.node(parent).map(|node| node.kind);
    if !crate::app_projects::creation_kind_allowed(project.profile, parent_kind, kind) {
        return None;
    }
    let branch_word = t(lang, "node.branch");
    let title_word = crate::i18n::node_label(kind, lang);
    let linear_profile = matches!(project.profile, crate::graph::WorkspaceProfile::Screenplay | crate::graph::WorkspaceProfile::Novel);
    // Flow appends must follow the same single spine edge that `flow_sequence` traverses.
    // If the parent already owns a spine child, inserting between them keeps the new node
    // on the traversed path instead of adding it as an ignored sibling branch.
    let next = project.node(parent).and_then(|node| {
        if node.kind == NodeKind::Choice || node.kind.is_terminal() || node.kind.is_attached() {
            return None;
        }
        let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
        project.spine_child(node, &children)
    });
    if let Some(next_id) = next {
        if let Some(new_id) = project.insert_node_between(parent, next_id, kind, 300.0, branch_word, title_word) {
            return Some(new_id);
        }
        if linear_profile {
            return None;
        }
    }
    project.add_typed_branch(parent, kind, 300.0, branch_word, title_word)
}

fn append_parent(project: &LoreCraftProject, source: u64) -> u64 {
    let mut current = source;
    let mut visited = std::collections::HashSet::new();
    loop {
        if !visited.insert(current) {
            return current;
        }
        let Some(node) = project.node(current) else {
            return current;
        };
        if node.kind == NodeKind::Choice {
            let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
            if let Some(next) = project.spine_child(node, &children) {
                return next;
            }
        }
        if !node.kind.is_terminal() && !node.kind.is_attached() {
            return current;
        }
        let Some(parent) = project.parent_of(current) else {
            return current;
        };
        current = parent;
    }
}

fn choice_primary_title(project: &LoreCraftProject, choice_id: u64) -> Option<String> {
    let node = project.node(choice_id)?;
    if node.kind != NodeKind::Choice {
        return None;
    }
    let option_id = node
        .primary_option_id
        .filter(|id| {
            node.outputs.iter().any(|port| port.target == Some(*id)) && project.node(*id).is_some_and(|child| child.kind == NodeKind::Option)
        })
        .or_else(|| {
            let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
            project.spine_child(node, &children).filter(|id| project.node(*id).is_some_and(|child| child.kind == NodeKind::Option))
        });
    option_id.and_then(|id| project.node(id)).map(|option| option.title.clone()).filter(|title| !title.trim().is_empty())
}

fn title_page_editor(ui: &mut egui::Ui, node: &mut GraphNode, lang: Lang) -> bool {
    let palette = theme::palette(ui.ctx());
    let mut commit = false;
    if node.title_page.is_none() {
        node.title_page = Some(Default::default());
    }
    if let Some(meta) = node.title_page.as_mut() {
        let title_id = egui::Id::new(("focus_title_page_title", node.id));
        ui.add_space(6.0);
        let title_response = ui.add(
            egui::TextEdit::singleline(&mut meta.title)
                .id(title_id)
                .frame(false)
                .desired_width(f32::INFINITY)
                .font(egui::FontId::new(30.0, egui::FontFamily::Proportional))
                .text_color(palette.text)
                .hint_text(egui::RichText::new(t(lang, "title_page.title")).color(palette.muted)),
        );
        commit |= field_committed(ui, title_id, &title_response);

        ui.add_space(14.0);
        let author_id = egui::Id::new(("focus_title_page_author", node.id));
        script_field(ui, author_id, &mut meta.author, t(lang, "title_page.author"), palette, &mut commit);
        let date_id = egui::Id::new(("focus_title_page_date", node.id));
        script_field(ui, date_id, &mut meta.draft_date, t(lang, "title_page.draft_date"), palette, &mut commit);
        let contact_id = egui::Id::new(("focus_title_page_contact", node.id));
        script_field(ui, contact_id, &mut meta.contact, t(lang, "title_page.contact"), palette, &mut commit);
        ui.add_space(8.0);
        let logline_id = egui::Id::new(("focus_title_page_logline", node.id));
        script_field_multiline(ui, logline_id, &mut meta.logline, t(lang, "title_page.logline"), palette, &mut commit);
    }
    node.sync_title_page_title(t(lang, "node.title_page"));
    commit
}

fn script_field(ui: &mut egui::Ui, id: egui::Id, value: &mut String, label: &str, palette: theme::Palette, commit: &mut bool) {
    ui.label(egui::RichText::new(label).small().color(palette.muted));
    let deleted = crate::properties_ui::handle_delete_next_word(ui, id, value);
    let response = ui.add(
        egui::TextEdit::singleline(value)
            .id(id)
            .frame(false)
            .desired_width(f32::INFINITY)
            .text_color(palette.text)
            .hint_text(egui::RichText::new(label).color(palette.muted)),
    );
    if deleted {
        ui.ctx().data_mut(|data| data.insert_temp(id, true));
    }
    *commit |= field_committed(ui, id, &response) || (deleted && !response.has_focus());
}

fn script_field_multiline(ui: &mut egui::Ui, id: egui::Id, value: &mut String, label: &str, palette: theme::Palette, commit: &mut bool) {
    ui.label(egui::RichText::new(label).small().color(palette.muted));
    let deleted = crate::properties_ui::handle_delete_next_word(ui, id, value);
    let response = ui.add(
        egui::TextEdit::multiline(value)
            .id(id)
            .frame(false)
            .desired_width(f32::INFINITY)
            .desired_rows(4)
            .text_color(palette.text)
            .hint_text(egui::RichText::new(label).color(palette.muted)),
    );
    if deleted {
        ui.ctx().data_mut(|data| data.insert_temp(id, true));
    }
    *commit |= field_committed(ui, id, &response) || (deleted && !response.has_focus());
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

fn flow_state_editor(ui: &mut egui::Ui, node: &mut GraphNode, characters: &[Character], lang: Lang, node_id: u64) -> bool {
    let palette = theme::palette(ui.ctx());
    let mut changed = false;
    ui.label(egui::RichText::new(t(lang, "state.title")).small().color(palette.muted));
    let mut remove = None;
    for (index, change) in node.state_changes.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt(("focus_flow_state_character", node_id, index))
                .selected_text(
                    characters
                        .iter()
                        .find(|character| character.id == change.character_id)
                        .map(|character| character.name.to_uppercase())
                        .unwrap_or_else(|| "—".to_string()),
                )
                .show_ui(ui, |ui| {
                    for character in characters {
                        changed |= ui.selectable_value(&mut change.character_id, character.id, character.name.to_uppercase()).changed();
                    }
                });
            let key_id = egui::Id::new(("focus_flow_state_key", node_id, index));
            let key_deleted = crate::properties_ui::handle_delete_next_word(ui, key_id, &mut change.key);
            let key_response = ui.add(egui::TextEdit::singleline(&mut change.key).id(key_id).desired_width(80.0));
            if key_deleted {
                ui.ctx().data_mut(|data| data.insert_temp(key_id, true));
            }
            changed |= key_response.changed() || key_deleted;
            egui::ComboBox::from_id_salt(("focus_flow_state_op", node_id, index))
                .selected_text(match change.op {
                    crate::characters::StateOp::Set => t(lang, "state.set"),
                    crate::characters::StateOp::Add => t(lang, "state.add"),
                })
                .show_ui(ui, |ui| {
                    changed |= ui.selectable_value(&mut change.op, crate::characters::StateOp::Set, t(lang, "state.set")).changed();
                    changed |= ui.selectable_value(&mut change.op, crate::characters::StateOp::Add, t(lang, "state.add")).changed();
                });
            let value_id = egui::Id::new(("focus_flow_state_value", node_id, index));
            let value_deleted = crate::properties_ui::handle_delete_next_word(ui, value_id, &mut change.value);
            let value_response = ui.add(egui::TextEdit::singleline(&mut change.value).id(value_id).desired_width(80.0));
            if value_deleted {
                ui.ctx().data_mut(|data| data.insert_temp(value_id, true));
            }
            changed |= value_response.changed() || value_deleted;
            if ui.small_button("×").clicked() {
                remove = Some(index);
            }
        });
    }
    if let Some(index) = remove {
        node.state_changes.remove(index);
        changed = true;
    }
    if ui.button(t(lang, "state.add_change")).clicked() {
        node.state_changes.push(crate::characters::StateChange {
            character_id: characters.first().map(|character| character.id).unwrap_or(0),
            key: String::new(),
            op: crate::characters::StateOp::Set,
            value: String::new(),
        });
        changed = true;
    }
    changed
}

fn dialogue_editor(ui: &mut egui::Ui, node: &mut GraphNode, characters: &[Character], lang: Lang) {
    let mut lines: Vec<DialogueLine> = (0..node.dialogue_line_count()).filter_map(|i| node.dialogue_line(i).map(|line| line.into_owned())).collect();
    let selection_id = egui::Id::new(("dialogue_selection", node.id));
    let mut selected = ui.ctx().data(|data| data.get_temp::<usize>(selection_id)).filter(|&i| i < lines.len());
    let filter_id = egui::Id::new(("dialogue_search_filter", node.id));
    let mut filter_text = ui.ctx().data(|data| data.get_temp::<String>(filter_id)).unwrap_or_default();
    let mut changed = false;
    let palette = theme::palette(ui.ctx());

    let stable_width = ui.available_width().max(1.0);
    let stable_height = ui.available_height().max(120.0);
    ui.set_min_size(egui::vec2(stable_width, stable_height));
    ui.set_max_height(stable_height);

    ui.horizontal_top(|ui| {
        // Left column: 200px fixed width sidebar
        ui.allocate_ui_with_layout(egui::vec2(200.0, ui.available_height()), egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.set_width(200.0);
            ui.strong(t(lang, "characters.title"));
            ui.add_space(4.0);
            let search_response = ui.add(
                egui::TextEdit::singleline(&mut filter_text)
                    .id(egui::Id::new(("dialogue_search_edit", node.id)))
                    .desired_width(f32::INFINITY)
                    .hint_text(egui::RichText::new(t(lang, "dialogue.search_filter")).color(palette.muted)),
            );
            if search_response.changed() {
                ui.ctx().data_mut(|data| data.insert_temp(filter_id, filter_text.clone()));
            }
            ui.add_space(6.0);

            let available_height = ui.available_height();
            egui::ScrollArea::vertical().id_salt(("dialogue_characters_scroll", node.id)).max_height(available_height).show(ui, |ui| {
                let query = filter_text.to_lowercase();
                for character in characters {
                    if !query.is_empty() && !character.name.to_lowercase().contains(&query) {
                        continue;
                    }
                    let is_active_speaker = selected.and_then(|i| lines.get(i)).is_some_and(|line| line.speaker_id == Some(character.id));

                    ui.horizontal(|ui| {
                        let color = egui::Color32::from_rgb(character.color[0], character.color[1], character.color[2]);
                        let (_, rect) = ui.allocate_space(egui::vec2(10.0, 14.0));
                        ui.painter().circle_filled(rect.center(), 4.0, color);

                        if ui.selectable_label(is_active_speaker, &character.name).clicked() {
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

        // Subtle 1px vertical palette.border divider
        let (_, divider_rect) = ui.allocate_space(egui::vec2(1.0, ui.available_height()));
        ui.painter().rect_filled(divider_rect, 0.0, palette.border);
        ui.add_space(8.0);

        // Right column: remaining available width
        ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
            ui.horizontal(|ui| {
                let default_speaker = if let Some(i) = selected {
                    lines.get(i).and_then(|l| l.speaker_id)
                } else {
                    lines.last().and_then(|l| l.speaker_id).or_else(|| characters.first().map(|c| c.id))
                };
                if ui.button(t(lang, "dialogue.add_line")).clicked() {
                    lines.push(DialogueLine { speaker_id: default_speaker, text: String::new() });
                    selected = Some(lines.len() - 1);
                    changed = true;
                }
            });
            ui.add_space(6.0);

            let mut action = None;
            let line_count = lines.len();
            egui::ScrollArea::vertical().id_salt(("dialogue_lines_scroll", node.id)).show(ui, |ui| {
                for (index, line) in lines.iter_mut().enumerate() {
                    ui.push_id((node.id, index), |ui| {
                        let is_selected = selected == Some(index);
                        let card_frame = egui::Frame::new()
                            .fill(if is_selected { palette.selected } else { palette.card })
                            .stroke(egui::Stroke::new(1.0_f32, palette.border))
                            .corner_radius(egui::CornerRadius::same(6))
                            .inner_margin(egui::Margin::symmetric(10, 8));

                        card_frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                if ui.selectable_label(is_selected, format!("{}", index + 1)).clicked() {
                                    selected = Some(index);
                                }
                                let speaker_name = line
                                    .speaker_id
                                    .and_then(|id| characters.iter().find(|c| c.id == id))
                                    .map(|c| c.name.as_str())
                                    .unwrap_or_else(|| t(lang, "option.none"));

                                let color = line
                                    .speaker_id
                                    .and_then(|id| characters.iter().find(|c| c.id == id))
                                    .map(|c| egui::Color32::from_rgb(c.color[0], c.color[1], c.color[2]))
                                    .unwrap_or(palette.muted);

                                let (_, dot_rect) = ui.allocate_space(egui::vec2(8.0, 14.0));
                                ui.painter().circle_filled(dot_rect.center(), 3.5, color);

                                egui::ComboBox::from_id_salt("speaker_combo").selected_text(speaker_name).show_ui(ui, |ui| {
                                    changed |= ui.selectable_value(&mut line.speaker_id, None, t(lang, "option.none")).changed();
                                    for character in characters {
                                        changed |= ui.selectable_value(&mut line.speaker_id, Some(character.id), &character.name).changed();
                                    }
                                });

                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.button("×").on_hover_text(t(lang, "dialogue.delete_line")).clicked() {
                                        action = Some((index, None));
                                    }
                                    if ui
                                        .add_enabled(index + 1 < line_count, egui::Button::new("↓"))
                                        .on_hover_text(t(lang, "dialogue.move_down"))
                                        .clicked()
                                    {
                                        action = Some((index, Some(index + 1)));
                                    }
                                    if ui.add_enabled(index > 0, egui::Button::new("↑")).on_hover_text(t(lang, "dialogue.move_up")).clicked() {
                                        action = Some((index, Some(index.saturating_sub(1))));
                                    }
                                });
                            });

                            ui.add_space(4.0);
                            let line_id = egui::Id::new(("focus_dialogue_line", node.id, index));
                            let deleted = crate::properties_ui::handle_delete_next_word(ui, line_id, &mut line.text);
                            let editor = ui.add(
                                egui::TextEdit::multiline(&mut line.text)
                                    .id(line_id)
                                    .frame(false)
                                    .desired_width(f32::INFINITY)
                                    .desired_rows(1)
                                    .text_color(palette.text)
                                    .hint_text(egui::RichText::new(t(lang, "node.content_hint")).color(palette.muted)),
                            );
                            changed |= deleted || editor.changed();
                            if editor.has_focus() {
                                selected = Some(index);
                            }
                        });
                        ui.add_space(6.0);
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
    });

    if let Some(idx) = selected {
        ui.ctx().data_mut(|data| data.insert_temp(selection_id, idx));
    } else {
        ui.ctx().data_mut(|data| data.remove_temp::<usize>(selection_id));
    }

    if changed {
        node.prepare_dialogue_edit();
        node.dialogue_lines = lines;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn linear_profiles_insert_flow_nodes_along_the_spine() {
        for profile in [crate::graph::WorkspaceProfile::Screenplay, crate::graph::WorkspaceProfile::Novel] {
            let mut project = LoreCraftProject::new_empty("Flow");
            project.profile = profile;
            let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
            let tail = create_flow_node(&mut project, scene, NodeKind::Scene, Lang::En, false).expect("append tail");
            let inserted = create_flow_node(&mut project, scene, NodeKind::Dialogue, Lang::En, false).expect("insert along spine");
            let scene_node = project.node(scene).expect("scene");
            let scene_children: Vec<u64> = scene_node.outputs.iter().filter_map(|port| port.target).collect();
            assert_eq!(project.spine_child(scene_node, &scene_children), Some(inserted));
            let inserted_node = project.node(inserted).expect("inserted");
            let inserted_children: Vec<u64> = inserted_node.outputs.iter().filter_map(|port| port.target).collect();
            assert_eq!(project.spine_child(inserted_node, &inserted_children), Some(tail));
        }
    }

    #[test]
    fn flow_appends_chapter_as_spine_child() {
        let mut project = LoreCraftProject::new_empty("Flow");
        project.profile = crate::graph::WorkspaceProfile::Novel;
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let chapter = create_flow_node(&mut project, scene, NodeKind::Chapter, Lang::En, false).expect("chapter");
        let scene_node = project.node(scene).expect("scene");
        let children: Vec<u64> = scene_node.outputs.iter().filter_map(|port| port.target).collect();
        assert_eq!(project.spine_child(scene_node, &children), Some(chapter));
    }

    #[test]
    fn flow_appends_keep_new_nodes_at_end_of_flow_sequence() {
        for profile in [crate::graph::WorkspaceProfile::Game, crate::graph::WorkspaceProfile::Novel, crate::graph::WorkspaceProfile::Screenplay] {
            let mut project = LoreCraftProject::new_empty("Flow");
            project.profile = profile;
            let title = project.nodes[0].id;
            project.nodes.truncate(1);
            project.nodes[0].outputs.clear();
            let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter 1").unwrap();
            let scene = project.add_typed_branch(chapter, NodeKind::Scene, 300.0, "Branch", "Scene 1").unwrap();
            let mut expected = vec![title, chapter, scene];
            for kind in [NodeKind::Dialogue, NodeKind::Scene, NodeKind::Chapter] {
                let last = *project.flow_sequence(scene).last().expect("flow sequence");
                let new_id = create_flow_node(&mut project, last, kind, Lang::En, false).expect("append");
                expected.push(new_id);
                assert_eq!(project.flow_sequence(new_id), expected, "profile={profile:?}, kind={kind:?}");
            }
        }
    }

    #[test]
    fn flow_appends_without_chapters_keep_all_nodes_visible_in_order() {
        for profile in [crate::graph::WorkspaceProfile::Game, crate::graph::WorkspaceProfile::Novel, crate::graph::WorkspaceProfile::Screenplay] {
            let mut project = LoreCraftProject::new_empty("Flow");
            project.profile = profile;
            let title = project.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).unwrap().id;
            let scene_one = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
            let scene_two = project.add_typed_branch(scene_one, NodeKind::Scene, 300.0, "Branch", "Scene 2").unwrap();
            assert_eq!(project.flow_sequence(scene_two), vec![title, scene_one, scene_two]);
            let mut expected = vec![title, scene_one, scene_two];
            for kind in [NodeKind::Scene, NodeKind::Dialogue, NodeKind::Chapter] {
                let last = *project.flow_sequence(scene_two).last().expect("flow sequence");
                let new_id = create_flow_node(&mut project, last, kind, Lang::En, false).expect("append");
                expected.push(new_id);
                assert_eq!(project.flow_sequence(new_id), expected, "profile={profile:?}, kind={kind:?}");
            }
        }
    }

    #[test]
    fn flow_append_inserts_on_traversed_edge_when_parent_already_has_spine_child() {
        let mut project = LoreCraftProject::new_empty("Flow");
        let title = project.nodes[0].id;
        let scene = project.nodes[1].id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Chapter 1").unwrap();
        let port = project.alloc_id();
        project.node_mut(chapter).unwrap().outputs.push(crate::graph::OutputPort { id: port, label: String::new(), target: Some(scene) });
        let flow = project.flow_sequence(chapter);
        assert_eq!(flow.last(), Some(&chapter));
        let appended = create_flow_node(&mut project, chapter, NodeKind::Dialogue, Lang::En, false).expect("append");
        let flow = project.flow_sequence(appended);
        assert_eq!(flow.last(), Some(&appended));
        for id in [title, scene, chapter, appended] {
            assert!(flow.contains(&id), "missing node {id} from {flow:?}");
        }
    }

    #[test]
    fn chronicle_template_flow_lists_all_nodes_and_accepts_appends() {
        let mut app = crate::app::LoreCraftApp::default();
        app.create_preset_project(crate::app::Preset::Chronicle);
        assert!(!app.focus_mode, "starter story should open in the structure editor, not Flow/Focus mode");
        assert!(matches!(app.focus_view_mode, FocusMode::Single));
        let expected: Vec<u64> = app.project.nodes.iter().filter(|node| !node.kind.is_attached()).map(|node| node.id).collect();
        let mut flow = app.project.flow_sequence(app.active_id.expect("active node"));
        assert_eq!(flow, expected);
        for kind in [NodeKind::Chapter, NodeKind::Scene, NodeKind::Dialogue] {
            let source = *flow.iter().rev().find(|id| app.project.node(**id).is_some_and(|node| !node.kind.is_terminal())).expect("append source");
            let new_id = create_flow_node(&mut app.project, source, kind, Lang::En, false).expect("append template node");
            flow = app.project.flow_sequence(new_id);
            assert!(flow.contains(&new_id), "profile template missing {new_id}: {flow:?}");
            assert!(expected.iter().all(|id| flow.contains(id)), "template nodes lost after append: {flow:?}");
        }
        let direct =
            create_flow_node(&mut app.project, *flow.last().expect("flow tail"), NodeKind::Scene, Lang::En, false).expect("append from tail");
        assert!(app.project.flow_sequence(direct).contains(&direct));
    }

    #[test]
    fn title_page_stays_at_top_of_flow_sequence() {
        let mut project = LoreCraftProject::new_empty("Flow");
        let title = project.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).unwrap().id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Act").unwrap();
        let scene = project.add_typed_branch(chapter, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let mut flow_ids = project.flow_sequence(scene);
        assert_eq!(flow_ids.first(), Some(&title));
        assert_eq!(flow_ids.iter().filter(|id| **id == title).count(), 1);
        ensure_title_page_in_flow(&project, &mut flow_ids);
        assert_eq!(flow_ids.first(), Some(&title));
        assert_eq!(flow_ids.iter().filter(|id| **id == title).count(), 1);
    }
}
