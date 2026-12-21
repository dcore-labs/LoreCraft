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
    let FocusState { sprint, view_mode, history, words, minutes } = state;
    let _ = minutes;

    let Some(active) = *active_id else {
        return FocusOutput { exit: true, ..Default::default() };
    };
    let Some(kind) = project.node(active).map(|node| node.kind) else {
        return FocusOutput { exit: true, ..Default::default() };
    };
    let active_title = project.node(active).map(|node| node.title.clone()).unwrap_or_default();
    let estimated_reading_time = if words == 0 { 0 } else { (words as f32 / 200.0).ceil() as usize };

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
    fn header(&mut self, ui: &mut egui::Ui, kind: NodeKind, active_title: &str) {
        let lang = self.lang;
        let palette = theme::palette(ui.ctx());
        let flow = *self.view_mode == FocusMode::Flow;
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_height(28.0);
            if !flow {
                ui.label(egui::RichText::new(crate::i18n::node_label(kind, lang)).small().color(palette.muted));
                // Always show title label for consistent vertical layout across node kinds
                let display_title = if active_title.trim().is_empty() { t(lang, "node_kind.title_page") } else { active_title };
                ui.label(egui::RichText::new(display_title).strong().color(palette.text));
                ui.separator();
            }
            ui.selectable_value(self.view_mode, FocusMode::Single, t(lang, "focus.mode.single"));
            ui.selectable_value(self.view_mode, FocusMode::Flow, t(lang, "focus.mode.flow"));
            if !flow {
                ui.add_enabled_ui(!self.sprint.is_active(), |ui| {
                    if !matches!(kind, NodeKind::Dialogue | NodeKind::Drawing | NodeKind::TitlePage) && ui.button(t(lang, "props.skeleton")).clicked()
                    {
                        self.out.insert_skeleton = true;
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(!self.sprint.is_active(), |ui| {
                    if ui.button(t(lang, "focus.exit")).clicked() {
                        self.out.exit = true;
                    }
                });
                if self.sprint.is_active() {
                    let (m, s) = self.sprint.remaining_mm_ss();
                    if ui.button(format!("{} ({:02}:{:02})", t(lang, "focus.stop"), m, s)).clicked() {
                        self.out.toggle_sprint = true;
                    }
                } else if ui.button(t(lang, "focus.sprint")).clicked() {
                    self.out.toggle_sprint = true;
                }
            });
        });
    }

    fn stats(&mut self, ui: &mut egui::Ui, estimated_reading_time: usize) {
        let palette = theme::palette(ui.ctx());
        let text = if self.sprint.is_active() {
            egui::RichText::new(t(self.lang, "props.sprint_lock")).color(palette.accent)
        } else {
            egui::RichText::new(format!(
                "{}: {}  |  {}: ~{} {}",
                t(self.lang, "props.words"),
                self.words,
                t(self.lang, "props.read"),
                estimated_reading_time,
                t(self.lang, "props.min")
            ))
            .color(palette.muted)
        };
        ui.label(text);
    }

    fn show_flow(&mut self, ui: &mut egui::Ui, active: u64, kind: NodeKind, active_title: &str, estimated_reading_time: usize) {
        let total_margin = 32.0;
        let column_width = flow_column_width(ui);

        ui.add_space(total_margin);
        ui.vertical_centered(|ui| {
            ui.allocate_ui_with_layout(egui::vec2(column_width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_width(column_width);
                self.header(ui, kind, active_title);
                ui.add_space(6.0);
                self.stats(ui, estimated_reading_time);
                ui.add_space(10.0);
            });
        });

        let lang = self.lang;
        let project = &mut *self.project;
        let active_id = &mut *self.active_id;
        let sprint_active = self.sprint.is_active();
        let history = &mut *self.history;

        let mut flow_ids = project.flow_sequence(active);
        if flow_ids.is_empty() || kind == NodeKind::Drawing {
            if let Some(parent) = project.parent_of(active) {
                let from_parent = project.flow_sequence(parent);
                if !from_parent.is_empty() {
                    flow_ids = from_parent;
                }
            }
        }
        ensure_title_page_in_flow(project, &mut flow_ids);

        let last_id = flow_ids.last().copied();
        let active_source = if kind == NodeKind::Drawing { last_id.unwrap_or(active) } else { active };
        let mut commit = false;
        let mut selected = None;
        let mut append_request = None;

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
                        if kind != NodeKind::Drawing && flow_node_block(ui, project, active, kind, lang, &mut commit) {
                            selected = Some(active);
                        }
                    } else {
                        for &id in &flow_ids {
                            let Some(node_kind) = project.node(id).map(|node| node.kind) else {
                                continue;
                            };
                            ui.push_id(("focus_flow_node", id), |ui| {
                                if flow_node_block(ui, project, id, node_kind, lang, &mut commit) {
                                    selected = Some(id);
                                }
                                if id == active {
                                    let palette = theme::palette(ui.ctx());
                                    ui.horizontal(|ui| {
                                        ui.label(egui::RichText::new("•").color(palette.accent));
                                    });
                                }
                            });
                            ui.add_space(18.0);
                        }
                    }

                    if let Some(last) = last_id {
                        ui.add_space(4.0);
                        flow_append_buttons(ui, project, last, lang, sprint_active, false, &mut append_request);
                    } else if kind != NodeKind::Drawing {
                        flow_append_buttons(ui, project, active_source, lang, sprint_active, true, &mut append_request);
                    }
                });
            });
        });

        if let Some(id) = selected {
            *active_id = Some(id);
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
                self.header(ui, kind, active_title);
                ui.add_space(4.0);
                self.stats(ui, estimated_reading_time);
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

fn flow_column_width(ui: &egui::Ui) -> f32 {
    let available = ui.available_width();
    (available - 64.0).clamp(240.0_f32.min(available), 760.0)
}

fn flow_node_block(ui: &mut egui::Ui, project: &mut LoreCraftProject, id: u64, node_kind: NodeKind, lang: Lang, commit: &mut bool) -> bool {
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
            });
            ui.add_space(4.0);

            if let Some(node) = project.node_mut(id) {
                let title_id = egui::Id::new(("focus_flow_title", id));
                let title_response = ui.add(
                    egui::TextEdit::singleline(&mut node.title)
                        .id(title_id)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .font(egui::FontId::new(20.0, egui::FontFamily::Proportional))
                        .text_color(palette.text)
                        .hint_text(t(lang, "props.name")),
                );
                *commit |= field_committed(ui, title_id, &title_response);
                ui.add_space(8.0);
                let content_id = egui::Id::new(("focus_flow_content", id));
                let deleted = crate::properties_ui::handle_delete_next_word(ui, content_id, &mut node.content);
                let content_response = ui.add(
                    egui::TextEdit::multiline(&mut node.content)
                        .id(content_id)
                        .frame(false)
                        .desired_width(f32::INFINITY)
                        .desired_rows(6)
                        .text_color(palette.text)
                        .hint_text(t(lang, "node.content_hint")),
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
}

fn ensure_title_page_in_flow(project: &LoreCraftProject, flow_ids: &mut Vec<u64>) {
    let Some(title_id) = project.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).map(|node| node.id) else {
        return;
    };
    if !flow_ids.is_empty() && flow_ids.first() != Some(&title_id) && !flow_ids.contains(&title_id) {
        flow_ids.insert(0, title_id);
    }
}

fn create_flow_node(project: &mut LoreCraftProject, source: u64, kind: NodeKind, lang: Lang, insert_after: bool) -> Option<u64> {
    let parent = append_parent(project, source);
    let parent_kind = project.node(parent).map(|node| node.kind);
    if !crate::app_projects::creation_kind_allowed(project.profile, parent_kind, kind) {
        return None;
    }
    let branch_word = t(lang, "node.branch");
    let title_word = crate::i18n::node_label(kind, lang);
    let linear_profile = matches!(project.profile, crate::graph::WorkspaceProfile::Screenplay | crate::graph::WorkspaceProfile::Novel);
    if insert_after || linear_profile {
        let should_insert = project.node(parent).is_some_and(|node| {
            if node.kind == NodeKind::Choice || node.kind.is_terminal() || node.kind.is_attached() {
                return false;
            }
            let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
            project.spine_child(node, &children).is_some()
        });
        if should_insert {
            let next = project.node(parent).and_then(|node| {
                let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
                project.spine_child(node, &children)
            });
            if let Some(next_id) = next {
                if let Some(new_id) = project.insert_node_between(parent, next_id, kind, 300.0, branch_word, title_word) {
                    return Some(new_id);
                }
            }
            if linear_profile {
                return None;
            }
        }
    }
    project.add_typed_branch(parent, kind, 300.0, branch_word, title_word)
}

fn append_parent(project: &LoreCraftProject, source: u64) -> u64 {
    let Some(node) = project.node(source) else {
        return source;
    };
    if node.kind == NodeKind::Choice {
        let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
        if let Some(next) = project.spine_child(node, &children) {
            return next;
        }
    }
    source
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
                .hint_text(t(lang, "title_page.title")),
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
    let response =
        ui.add(egui::TextEdit::singleline(value).id(id).frame(false).desired_width(f32::INFINITY).text_color(palette.text).hint_text(label));
    if deleted {
        ui.ctx().data_mut(|data| data.insert_temp(id, true));
    }
    *commit |= field_committed(ui, id, &response) || (deleted && !response.has_focus());
}

fn script_field_multiline(ui: &mut egui::Ui, id: egui::Id, value: &mut String, label: &str, palette: theme::Palette, commit: &mut bool) {
    ui.label(egui::RichText::new(label).small().color(palette.muted));
    let deleted = crate::properties_ui::handle_delete_next_word(ui, id, value);
    let response = ui.add(
        egui::TextEdit::multiline(value).id(id).frame(false).desired_width(f32::INFINITY).desired_rows(4).text_color(palette.text).hint_text(label),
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
