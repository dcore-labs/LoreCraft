use crate::app::FocusMode;
use crate::characters::Character;
use crate::graph::{DialogueLine, GraphNode, LoreCraftProject, NodeKind};
use crate::history::HistoryState;
use crate::i18n::{t, Lang};
use crate::theme;
use crate::timer::SprintTimer;
use eframe::egui;

/// Screenplay line/block flow used by the Focus Mode keyboard ergonomics.
/// The variants are stored in the existing `GraphNode::extra` map so that no
/// persisted schema change is required, and older projects fall back to the
/// existing `Scene`/`Dialogue` node kinds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ScreenplayBlock {
    Action,
    Character,
    Dialogue,
    Parenthetical,
    Transition,
}

const SCREENPLAY_BLOCK_KEY: &str = "screenplay_block";
const LINES_PER_PAGE: usize = 55;

impl ScreenplayBlock {
    pub fn cycle(self) -> Self {
        match self {
            Self::Action => Self::Character,
            Self::Character => Self::Dialogue,
            Self::Dialogue => Self::Parenthetical,
            Self::Parenthetical => Self::Transition,
            Self::Transition => Self::Action,
        }
    }

    /// Sensible following block when pressing Enter in Focus Mode.
    pub fn next_on_enter(self) -> Self {
        match self {
            Self::Character => Self::Dialogue,
            Self::Dialogue => Self::Action,
            Self::Parenthetical => Self::Dialogue,
            Self::Transition => Self::Action,
            Self::Action => Self::Action,
        }
    }

    pub fn node_kind(self) -> NodeKind {
        match self {
            Self::Action | Self::Transition => NodeKind::Scene,
            Self::Character | Self::Dialogue | Self::Parenthetical => NodeKind::Dialogue,
        }
    }

    fn storage_key(self) -> &'static str {
        match self {
            Self::Action => "action",
            Self::Character => "character",
            Self::Dialogue => "dialogue",
            Self::Parenthetical => "parenthetical",
            Self::Transition => "transition",
        }
    }

    fn from_storage_key(key: &str) -> Option<Self> {
        match key {
            "action" => Some(Self::Action),
            "character" => Some(Self::Character),
            "dialogue" => Some(Self::Dialogue),
            "parenthetical" => Some(Self::Parenthetical),
            "transition" => Some(Self::Transition),
            _ => None,
        }
    }

    pub fn from_node(node: &GraphNode) -> Option<Self> {
        if let Some(key) = node.extra.get(SCREENPLAY_BLOCK_KEY).and_then(serde_json::Value::as_str) {
            if let Some(block) = Self::from_storage_key(key) {
                return Some(block);
            }
        }
        match node.kind {
            NodeKind::Scene => Some(Self::Action),
            NodeKind::Dialogue => Some(Self::Dialogue),
            _ => None,
        }
    }

    pub fn apply_to_node(self, node: &mut GraphNode) {
        node.extra.insert(SCREENPLAY_BLOCK_KEY.to_string(), serde_json::Value::String(self.storage_key().to_string()));
        node.kind = self.node_kind();
    }

    pub fn label(self, lang: Lang) -> &'static str {
        let key = match self {
            Self::Action => "focus.block.action",
            Self::Character => "focus.block.character",
            Self::Dialogue => "focus.block.dialogue",
            Self::Parenthetical => "focus.block.parenthetical",
            Self::Transition => "focus.block.transition",
        };
        t(lang, key)
    }
}

/// Rough screenplay page estimate: one page per 55 lines.
pub fn estimate_pages(lines: usize) -> usize {
    if lines == 0 {
        0
    } else {
        lines.div_ceil(LINES_PER_PAGE)
    }
}

/// Count non-empty content lines across the project, including dialogue lines.
pub fn count_project_lines(project: &LoreCraftProject) -> usize {
    project
        .nodes
        .iter()
        .map(|node| {
            let mut lines = if node.kind == NodeKind::Dialogue && !node.dialogue_lines.is_empty() {
                0
            } else {
                node.content.lines().filter(|line| !line.trim().is_empty()).count()
            };
            if node.kind == NodeKind::Dialogue {
                for index in 0..node.dialogue_line_count() {
                    if let Some(line) = node.dialogue_line(index) {
                        lines += line.text.lines().filter(|line| !line.trim().is_empty()).count();
                    }
                }
            }
            lines
        })
        .sum()
}

/// Filter Story Bible characters for the inline autocomplete popup.
pub fn filter_characters<'a>(characters: &'a [Character], query: &str) -> Vec<&'a Character> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return characters.iter().collect();
    }
    characters.iter().filter(|character| character.name.to_lowercase().contains(&query)).collect()
}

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
    let estimated_pages = estimate_pages(count_project_lines(project));

    let mut ctx = FocusCtx { project, active_id, lang, sprint, view_mode, history, words, out: FocusOutput::default() };
    if *ctx.view_mode == FocusMode::Flow {
        ctx.show_flow(ui, active, kind, &active_title, estimated_reading_time, estimated_pages);
    } else {
        ctx.show_single(ui, active, kind, &active_title, estimated_reading_time, estimated_pages);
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
        ui.allocate_ui_with_layout(egui::vec2(ui.available_width(), 28.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_height(28.0);
            if !flow {
                ui.label(egui::RichText::new(crate::i18n::node_label(kind, lang)).small().color(palette.muted));
                // Always show title label for consistent vertical layout across node kinds
                let display_title = if active_title.trim().is_empty() { t(lang, "node_kind.title_page") } else { active_title };
                ui.label(egui::RichText::new(display_title).strong().color(palette.text));
                ui.separator();
            }
            ui.selectable_value(view_mode, FocusMode::Single, t(lang, "focus.mode.single"));
            ui.selectable_value(view_mode, FocusMode::Flow, t(lang, "focus.mode.flow"));
            if !flow {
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

    fn stats(ui: &mut egui::Ui, lang: Lang, sprint: &mut SprintTimer, words: usize, estimated_reading_time: usize, estimated_pages: usize) {
        let palette = theme::palette(ui.ctx());
        let text = if sprint.is_active() {
            egui::RichText::new(t(lang, "props.sprint_lock")).color(palette.accent)
        } else {
            egui::RichText::new(format!(
                "{}: {}  |  {}: ~{} {}  |  {}: ~{}",
                t(lang, "props.words"),
                words,
                t(lang, "props.read"),
                estimated_reading_time,
                t(lang, "props.min"),
                t(lang, "focus.page_estimate"),
                estimated_pages
            ))
            .small()
            .color(palette.muted)
        };
        ui.label(text);
    }

    fn show_flow(
        &mut self,
        ui: &mut egui::Ui,
        active: u64,
        kind: NodeKind,
        active_title: &str,
        estimated_reading_time: usize,
        estimated_pages: usize,
    ) {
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

        if let Some(new_id) = self.handle_screenplay_keys(ui, &flow_ids, lang) {
            active = new_id;
            kind = self.project.node(new_id).map(|node| node.kind).unwrap_or(kind);
            flow_ids = self.project.flow_sequence(new_id);
            ensure_title_page_in_flow(self.project, &mut flow_ids);
        }

        let view_mode = &mut *self.view_mode;
        let sprint = &mut *self.sprint;
        let words = self.words;
        let out = &mut self.out;
        let project = &mut *self.project;
        let active_id = &mut *self.active_id;
        let sprint_active = sprint.is_active();
        let history = &mut *self.history;
        let palette = theme::palette(ui.ctx());
        let characters = project.characters.clone();
        let mut commit = false;
        let mut selected = None;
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
                        Self::stats(ui, lang, sprint, words, estimated_reading_time, estimated_pages);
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
                                if kind != NodeKind::Drawing && flow_node_block(ui, project, active, kind, lang, &characters, &mut commit) {
                                    selected = Some(active);
                                }
                            } else {
                                for &id in &flow_ids {
                                    let Some(node_kind) = project.node(id).map(|node| node.kind) else {
                                        continue;
                                    };
                                    let response = ui
                                        .push_id(("focus_flow_node", id), |ui| {
                                            if flow_node_block(ui, project, id, node_kind, lang, &characters, &mut commit) {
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

    /// Handle screenplay Tab/Enter/autocomplete keys before widgets consume them.
    fn handle_screenplay_keys(&mut self, ui: &mut egui::Ui, flow_ids: &[u64], lang: Lang) -> Option<u64> {
        let focused = ui.ctx().memory(|memory| memory.focused())?;
        let (node_id, is_title) = focused_flow_field(focused, flow_ids)?;
        let block = self.project.node(node_id).and_then(ScreenplayBlock::from_node)?;
        let characters = self.project.characters.clone();
        let text = self.project.node(node_id).map(|node| if is_title { node.title.clone() } else { node.content.clone() }).unwrap_or_default();
        let matches = filter_characters(&characters, &text);
        let autocomplete_open = block == ScreenplayBlock::Character
            && !text.trim().is_empty()
            && !matches.is_empty()
            && !matches.iter().any(|character| character.name.eq_ignore_ascii_case(text.trim()));

        let tab = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
        let enter = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

        if autocomplete_open && (tab || enter) {
            if let Some(character) = matches.first() {
                let name = character.name.clone();
                if let Some(node) = self.project.node_mut(node_id) {
                    if is_title {
                        node.title = name;
                    } else {
                        node.content = name;
                    }
                }
                self.history.record(self.project, Some(node_id));
                ui.ctx().memory_mut(|memory| memory.request_focus(focused));
            }
            return None;
        }

        if tab {
            let next = block.cycle();
            if let Some(node) = self.project.node_mut(node_id) {
                next.apply_to_node(node);
            }
            self.history.record(self.project, Some(node_id));
            ui.ctx().memory_mut(|memory| memory.request_focus(focused));
            return None;
        }

        if enter {
            let next = block.next_on_enter();
            let new_id = create_flow_node(self.project, node_id, next.node_kind(), lang, false)?;
            if let Some(node) = self.project.node_mut(new_id) {
                next.apply_to_node(node);
            }
            *self.active_id = Some(new_id);
            self.history.record(self.project, Some(new_id));
            ui.ctx().memory_mut(|memory| memory.request_focus(egui::Id::new(("focus_flow_content", new_id))));
            return Some(new_id);
        }
        None
    }

    fn show_single(
        &mut self,
        ui: &mut egui::Ui,
        active: u64,
        kind: NodeKind,
        active_title: &str,
        estimated_reading_time: usize,
        estimated_pages: usize,
    ) {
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
                Self::stats(ui, self.lang, self.sprint, self.words, estimated_reading_time, estimated_pages);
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

fn focused_flow_field(focused: egui::Id, flow_ids: &[u64]) -> Option<(u64, bool)> {
    for &id in flow_ids {
        if focused == egui::Id::new(("focus_flow_title", id)) {
            return Some((id, true));
        }
        if focused == egui::Id::new(("focus_flow_content", id)) {
            return Some((id, false));
        }
    }
    None
}

fn flow_node_block(
    ui: &mut egui::Ui,
    project: &mut LoreCraftProject,
    id: u64,
    node_kind: NodeKind,
    lang: Lang,
    characters: &[Character],
    commit: &mut bool,
) -> bool {
    let palette = theme::palette(ui.ctx());
    let block = project.node(id).and_then(ScreenplayBlock::from_node);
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
                let label_text = block.map(|block| block.label(lang)).unwrap_or_else(|| crate::i18n::node_label(node_kind, lang));
                let label = egui::RichText::new(label_text).small().color(palette.muted);
                let hint = format!("{}\n{}", t(lang, "focus.screenplay_tab_cycle"), t(lang, "focus.screenplay_enter_next"));
                if ui.add(egui::Button::new(label).frame(false)).on_hover_text(hint).clicked() {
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

                if block == Some(ScreenplayBlock::Character) {
                    let focused_field = if title_response.has_focus() {
                        Some((true, title_id, title_response.rect))
                    } else if content_response.has_focus() {
                        Some((false, content_id, content_response.rect))
                    } else {
                        None
                    };
                    if let Some((is_title, field_id, rect)) = focused_field {
                        let query = if is_title { node.title.as_str() } else { node.content.as_str() };
                        let matches = filter_characters(characters, query);
                        let exact = matches.iter().any(|character| character.name.eq_ignore_ascii_case(query.trim()));
                        if !query.trim().is_empty() && !matches.is_empty() && !exact {
                            let mut picked = None;
                            let ctx = ui.ctx().clone();
                            egui::Area::new(egui::Id::new(("focus_char_popup", id)))
                                .order(egui::Order::Foreground)
                                .fixed_pos(egui::pos2(rect.left(), rect.bottom() + 2.0))
                                .show(&ctx, |ui| {
                                    egui::Frame::new()
                                        .fill(palette.card)
                                        .stroke(egui::Stroke::new(1.0_f32, palette.border))
                                        .corner_radius(egui::CornerRadius::same(6))
                                        .inner_margin(egui::Margin::same(6))
                                        .show(ui, |ui| {
                                            ui.set_max_width(rect.width().max(180.0));
                                            ui.label(egui::RichText::new(t(lang, "focus.character_autocomplete")).small().color(palette.muted));
                                            for character in matches.iter().take(8) {
                                                let label = egui::RichText::new(&character.name).color(palette.text);
                                                let button =
                                                    egui::Button::new(label).fill(palette.inset).stroke(egui::Stroke::new(1.0_f32, palette.border));
                                                if ui.add(button).on_hover_text(t(lang, "focus.autocomplete_select")).clicked() {
                                                    picked = Some(character.name.clone());
                                                }
                                            }
                                        });
                                });
                            if let Some(name) = picked {
                                if is_title {
                                    node.title = name;
                                } else {
                                    node.content = name;
                                }
                                *commit = true;
                                ui.ctx().memory_mut(|memory| memory.request_focus(field_id));
                            }
                        }
                    }
                }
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

    #[test]
    fn screenplay_block_cycling_and_enter_transitions() {
        assert_eq!(ScreenplayBlock::Action.cycle(), ScreenplayBlock::Character);
        assert_eq!(ScreenplayBlock::Character.cycle(), ScreenplayBlock::Dialogue);
        assert_eq!(ScreenplayBlock::Dialogue.cycle(), ScreenplayBlock::Parenthetical);
        assert_eq!(ScreenplayBlock::Parenthetical.cycle(), ScreenplayBlock::Transition);
        assert_eq!(ScreenplayBlock::Transition.cycle(), ScreenplayBlock::Action);

        assert_eq!(ScreenplayBlock::Character.next_on_enter(), ScreenplayBlock::Dialogue);
        assert_eq!(ScreenplayBlock::Dialogue.next_on_enter(), ScreenplayBlock::Action);
        assert_eq!(ScreenplayBlock::Parenthetical.next_on_enter(), ScreenplayBlock::Dialogue);
        assert_eq!(ScreenplayBlock::Transition.next_on_enter(), ScreenplayBlock::Action);
        assert_eq!(ScreenplayBlock::Action.next_on_enter(), ScreenplayBlock::Action);
    }

    #[test]
    fn character_autocomplete_filtering() {
        let characters = vec![
            Character {
                id: 1,
                name: "Inky".into(),
                role: String::new(),
                age: String::new(),
                color: [0, 0, 0],
                vars: Vec::new(),
                icon: None,
                icon_hidden: false,
            },
            Character {
                id: 2,
                name: "Lora".into(),
                role: String::new(),
                age: String::new(),
                color: [0, 0, 0],
                vars: Vec::new(),
                icon: None,
                icon_hidden: false,
            },
        ];
        let filtered = filter_characters(&characters, "in");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "Inky");

        let all = filter_characters(&characters, "   ");
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn page_estimate_calculation() {
        assert_eq!(estimate_pages(0), 0);
        assert_eq!(estimate_pages(55), 1);
        assert_eq!(estimate_pages(56), 2);
        assert_eq!(estimate_pages(110), 2);
    }
}
