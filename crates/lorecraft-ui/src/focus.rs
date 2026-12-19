use crate::characters::Character;
use crate::graph::{DialogueLine, GraphNode, NodeKind};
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

pub fn show(
    ui: &mut egui::Ui,
    node: &mut GraphNode,
    characters: &[Character],
    lang: Lang,
    sprint: &mut SprintTimer,
    words: usize,
    minutes: usize,
) -> FocusOutput {
    let mut out = FocusOutput::default();

    // Центрированная колонка
    let available_height = ui.available_height();
    let total_margin = 32.0; // 16.0 * 2
    let max_width = (ui.available_width() - total_margin).min(740.0);
    let width = if matches!(node.kind, NodeKind::Dialogue | NodeKind::Drawing) {
        (ui.available_width() - total_margin).max(0.0)
    } else {
        max_width.max(600.0)
    };

    ui.add_space(total_margin);
    ui.vertical_centered(|ui| {
        ui.allocate_ui(egui::vec2(width, available_height), |ui| {
            // Шапка
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(crate::i18n::node_label(node.kind, lang)).color(crate::theme::palette(ui.ctx()).node_color(node.kind)));
                ui.label(egui::RichText::new(&node.title).strong());
                ui.add_enabled_ui(!sprint.is_active(), |ui| {
                    if !matches!(node.kind, NodeKind::Dialogue | NodeKind::Drawing) && ui.button(t(lang, "props.skeleton")).clicked() {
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

            // Статистика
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

            // Редактор
            ui.add_space(4.0);
            if node.kind == NodeKind::Dialogue {
                ui.add_enabled_ui(!sprint.is_active(), |ui| dialogue_editor(ui, node, characters, lang));
            } else if node.kind == NodeKind::Drawing {
                ui.add_enabled_ui(!sprint.is_active(), |ui| drawing_editor(ui, node, lang));
            } else {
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
        });
    });
    ui.add_space(total_margin);
    out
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

#[derive(Clone, Copy)]
struct DrawingTool {
    color_index: usize,
    width: f32,
}

fn drawing_editor(ui: &mut egui::Ui, node: &mut GraphNode, lang: Lang) {
    let palette = crate::theme::palette(ui.ctx());
    let tool_id = egui::Id::new(("focus_drawing_tool", node.id));
    let default_index = if palette.paper { 0 } else { 1 };
    let mut tool = ui.ctx().data(|data| data.get_temp::<DrawingTool>(tool_id)).unwrap_or(DrawingTool { color_index: default_index, width: 4.0 });
    tool.color_index = tool.color_index.min(crate::node_ui::DRAWING_COLORS.len() - 1);
    tool.width = tool.width.clamp(1.0, 24.0);

    ui.horizontal_wrapped(|ui| {
        for (index, color) in crate::node_ui::DRAWING_COLORS.iter().enumerate() {
            let fill = egui::Color32::from_rgba_unmultiplied(color[0], color[1], color[2], color[3]);
            let selected = tool.color_index == index;
            let stroke = egui::Stroke::new(if selected { 2.5_f32 } else { 1.0_f32 }, if selected { palette.accent } else { palette.border });
            if ui.add(egui::Button::new("").fill(fill).stroke(stroke).min_size(egui::vec2(26.0, 22.0))).clicked() {
                tool.color_index = index;
            }
        }
        ui.add(egui::Slider::new(&mut tool.width, 1.0..=24.0).step_by(0.5).text(t(lang, "focus.drawing_width")));
        if ui.add_enabled(!node.drawing_strokes.is_empty(), egui::Button::new(t(lang, "focus.drawing_undo"))).clicked() {
            node.drawing_strokes.pop();
        }
        if ui.add_enabled(!node.drawing_strokes.is_empty(), egui::Button::new(t(lang, "focus.drawing_clear"))).clicked() {
            node.drawing_strokes.clear();
        }
    });
    ui.ctx().data_mut(|data| data.insert_temp(tool_id, tool));

    let width = ui.available_width().max(1.0);
    let canvas_height = (ui.available_height() - 90.0).clamp(240.0, 700.0);
    let (rect, _response) = ui.allocate_exact_size(egui::vec2(width, canvas_height), egui::Sense::click_and_drag());
    let painter = ui.painter().with_clip_rect(rect);
    painter.rect_filled(rect, egui::CornerRadius::same(8), crate::node_ui::drawing_surface_color(&palette));
    painter.rect_stroke(rect, egui::CornerRadius::same(8), egui::Stroke::new(1.0_f32, palette.border), egui::StrokeKind::Inside);

    let drag_id = egui::Id::new(("focus_drawing_drag", node.id));
    let mut active = ui.ctx().data(|data| data.get_temp::<bool>(drag_id).unwrap_or(false));
    let (pressed, down, pointer_pos) =
        ui.input(|input| (input.pointer.primary_pressed(), input.pointer.primary_down(), input.pointer.interact_pos()));
    let normalize = |pos: egui::Pos2| -> [f32; 2] {
        [((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0), ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0)]
    };
    if pressed && pointer_pos.is_some_and(|pos| rect.contains(pos)) {
        if let Some(pos) = pointer_pos {
            node.drawing_strokes.push(crate::graph::DrawingStroke {
                color: crate::node_ui::DRAWING_COLORS[tool.color_index],
                width: tool.width,
                points: vec![normalize(pos)],
            });
            active = true;
            ui.ctx().request_repaint();
        }
    }
    if active {
        if down {
            if let Some(pos) = pointer_pos {
                let next = normalize(pos);
                if let Some(stroke) = node.drawing_strokes.last_mut() {
                    let last = stroke.points.last().copied().unwrap_or(next);
                    let dx = next[0] - last[0];
                    let dy = next[1] - last[1];
                    if dx * dx + dy * dy > 0.0000025 {
                        stroke.points.push(next);
                        ui.ctx().request_repaint();
                    }
                }
            }
        } else {
            active = false;
        }
    }
    ui.ctx().data_mut(|data| data.insert_temp(drag_id, active));
    crate::node_ui::paint_drawing_strokes(&painter, rect.shrink(4.0), &node.drawing_strokes);
}
