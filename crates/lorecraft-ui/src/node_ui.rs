use crate::graph::{GraphNode, NodeKind};
use crate::i18n::t;
use eframe::egui;
use std::collections::HashMap;
use std::collections::HashSet;

pub const RENDER_SCALE: f32 = 2.0;
pub const WING_W: f32 = 176.0;
pub const WING_GAP: f32 = 8.0;

const REFERENCE_TILT_RADIANS: f32 = 0.043_633_23;

fn rotate_around_center(center: egui::Pos2, rotation: egui::emath::Rot2, point: egui::Pos2) -> egui::Pos2 {
    center + rotation * (point - center)
}

/// Top-center pushpin anchor in the rotated Reference sticker's local frame.
pub fn reference_pin_position(rect: egui::Rect) -> egui::Pos2 {
    let center = rect.center();
    let rotation = egui::emath::Rot2::from_angle(REFERENCE_TILT_RADIANS);
    rotate_around_center(center, rotation, egui::pos2(rect.center().x, rect.top() + 2.0 * RENDER_SCALE))
}

fn show_reference_wing(
    ui: &mut egui::Ui,
    content: WingContent<'_>,
    active_id: &mut Option<u64>,
    node_id: u64,
    double_clicked: &mut Option<u64>,
) -> egui::Rect {
    let WingContent { rect, title, text, color } = content;
    let palette = crate::theme::palette(ui.ctx());
    let painter = ui.painter();
    let header_font = egui::FontId::proportional(12.0 * RENDER_SCALE);
    let body_font = egui::FontId::monospace(22.0);
    let pad_x = 8.0 * RENDER_SCALE;
    let header_pad_y = 4.0;
    let header_galley = painter.layout_no_wrap(title.to_string(), header_font, palette.header_text_color(NodeKind::TitlePage));
    let header_height = header_galley.size().y + header_pad_y * 2.0;
    let body_text = if text.is_empty() { " " } else { text };
    let body_galley = painter.layout(body_text.to_string(), body_font, palette.text, (rect.width() - pad_x * 2.0).max(1.0));
    let body_pad_top = 4.0 * RENDER_SCALE;
    let body_pad_y = 5.0 * RENDER_SCALE;
    let body_height = body_pad_y * 2.0 + body_pad_top + body_galley.size().y;
    let actual = egui::Rect::from_min_size(rect.min, egui::vec2(rect.width(), header_height + body_height));
    let center = actual.center();
    let rotation = egui::emath::Rot2::from_angle(REFERENCE_TILT_RADIANS);
    let rotate = |point: egui::Pos2| rotate_around_center(center, rotation, point);
    let corners = vec![rotate(actual.left_top()), rotate(actual.right_top()), rotate(actual.right_bottom()), rotate(actual.left_bottom())];
    let shadow_corners = corners.iter().map(|point| *point + egui::vec2(3.0, 4.0)).collect();
    painter.add(egui::Shape::convex_polygon(shadow_corners, egui::Color32::from_black_alpha(38), egui::Stroke::NONE));
    painter.add(egui::Shape::convex_polygon(corners.clone(), palette.reference_wing, egui::Stroke::NONE));
    let header_bottom = actual.top() + header_height;
    let header_corners = vec![
        rotate(actual.left_top()),
        rotate(actual.right_top()),
        rotate(egui::pos2(actual.right(), header_bottom)),
        rotate(egui::pos2(actual.left(), header_bottom)),
    ];
    painter.add(egui::Shape::convex_polygon(header_corners, color, egui::Stroke::NONE));
    painter.add(egui::Shape::closed_line(corners, egui::Stroke::new(RENDER_SCALE, egui::Color32::from_rgb(138, 130, 114))));
    let header_pos = egui::pos2(actual.left() + pad_x, actual.top() + header_pad_y);
    painter.add(
        egui::epaint::TextShape::new(rotate(header_pos), header_galley, palette.header_text_color(NodeKind::TitlePage))
            .with_angle(REFERENCE_TILT_RADIANS),
    );
    let body_pos = egui::pos2(actual.left() + pad_x, actual.top() + header_height + body_pad_y + body_pad_top);
    painter.add(egui::epaint::TextShape::new(rotate(body_pos), body_galley, palette.text).with_angle(REFERENCE_TILT_RADIANS));
    let pin = reference_pin_position(actual);
    painter.circle_filled(pin, 4.0 * RENDER_SCALE, egui::Color32::from_rgb(214, 62, 62));
    painter.circle_stroke(pin, 4.0 * RENDER_SCALE, egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(62, 35, 34)));
    painter.circle_filled(pin + egui::vec2(-2.0, -2.0), RENDER_SCALE, egui::Color32::from_rgb(255, 175, 166));
    let hit = ui.interact(actual, egui::Id::new(("node_click", "ref", node_id)), egui::Sense::click());
    if hit.clicked() {
        *active_id = Some(node_id);
    }
    if hit.double_clicked() {
        *active_id = Some(node_id);
        *double_clicked = Some(node_id);
    }
    actual
}

pub struct WingContent<'a> {
    pub rect: egui::Rect,
    pub title: &'a str,
    pub text: &'a str,
    pub color: egui::Color32,
}

pub fn show_wing(
    ui: &mut egui::Ui,
    content: WingContent<'_>,
    active_id: &mut Option<u64>,
    node_id: u64,
    kind_tag: &'static str,
    double_clicked: &mut Option<u64>,
) -> egui::Rect {
    if kind_tag == "ref" {
        return show_reference_wing(ui, content, active_id, node_id, double_clicked);
    }
    let WingContent { rect, title, text, color } = content;
    let wing_stroke = egui::Stroke::new(RENDER_SCALE, crate::theme::palette(ui.ctx()).border);
    let gameplay = kind_tag == "gameplay";
    let lore = kind_tag == "lore";
    let body_color = if gameplay {
        crate::theme::palette(ui.ctx()).gameplay_wing
    } else if lore {
        crate::theme::palette(ui.ctx()).lore_wing
    } else {
        crate::theme::palette(ui.ctx()).card
    };
    let mut header_rect = rect;
    let mut body_rect = rect;
    let response = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
        egui::Frame::NONE.fill(body_color).stroke(egui::Stroke::NONE).show(ui, |ui| {
            ui.set_min_width(rect.width());
            ui.set_max_width(rect.width());
            let header = egui::Frame::NONE.fill(color).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                let mut label = egui::RichText::new(title)
                    .font(egui::FontId::proportional(12.0 * RENDER_SCALE))
                    .color(crate::theme::palette(ui.ctx()).header_text_color(NodeKind::TitlePage));
                if gameplay || lore {
                    ui.set_min_width(rect.width() - 16.0);
                    ui.set_max_width(rect.width() - 16.0);
                }
                if gameplay {
                    label = label.color(crate::theme::palette(ui.ctx()).text);
                }
                ui.add(egui::Label::new(label));
                if gameplay {
                    ui.allocate_space(egui::vec2((rect.width() - 16.0).max(0.0), 0.0));
                }
            });
            header_rect = header.response.rect;
            let body = egui::Frame::NONE
                .inner_margin(egui::Margin {
                    left: (8.0 * RENDER_SCALE + if lore { 4.0 * RENDER_SCALE } else { 0.0 }) as i8,
                    right: (8.0 * RENDER_SCALE) as i8,
                    top: (5.0 * RENDER_SCALE) as i8,
                    bottom: (5.0 * RENDER_SCALE) as i8,
                })
                .show(ui, |ui| {
                    ui.add_space(4.0 * RENDER_SCALE);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(if text.is_empty() { " " } else { text })
                                .font(egui::FontId::monospace(22.0))
                                .color(crate::theme::palette(ui.ctx()).text),
                        )
                        .wrap(),
                    );
                });
            body_rect = body.response.rect;
        });
    });
    if lore {
        let strip =
            egui::Rect::from_min_max(egui::pos2(body_rect.min.x, body_rect.min.y), egui::pos2(body_rect.min.x + 3.0 * RENDER_SCALE, body_rect.max.y));
        ui.painter().rect_filled(strip, 0.0, egui::Color32::from_rgb(214, 157, 65));
    }
    if gameplay {
        let dot = egui::pos2(rect.right() - 8.0 * RENDER_SCALE, header_rect.center().y);
        ui.painter().circle_filled(dot, 3.0 * RENDER_SCALE, egui::Color32::from_rgb(137, 224, 190));
        ui.painter().line_segment(
            [header_rect.left_top(), header_rect.right_top()],
            egui::Stroke::new(1.5 * RENDER_SCALE, egui::Color32::from_rgb(137, 224, 190)),
        );
    }
    ui.painter().rect_stroke(response.response.rect, egui::CornerRadius::ZERO, wing_stroke, egui::StrokeKind::Inside);
    let rect = response.response.rect;
    let hit = ui.interact(rect, egui::Id::new(("node_click", kind_tag, node_id)), egui::Sense::click());
    if hit.clicked() {
        *active_id = Some(node_id);
    }
    if hit.double_clicked() {
        *active_id = Some(node_id);
        *double_clicked = Some(node_id);
    }
    rect
}

pub fn node_width(node: &GraphNode) -> f32 {
    node.width.clamp(160.0, 720.0)
}

fn format_dialogue_speaker_body(name: &str, age: &str) -> String {
    let name = name.trim().to_uppercase();
    let age = age.trim();
    if age.is_empty() {
        format!("[{name}]")
    } else {
        format!("[{name} ({age})]")
    }
}

pub fn format_dialogue_speaker(name: &str, age: &str) -> String {
    format!("~~~~{}~~~~", format_dialogue_speaker_body(name, age))
}

pub fn show_dialogue_speaker_header(ui: &mut egui::Ui, name: &str, age: &str, tilde_color: egui::Color32, font_id: egui::FontId) {
    let text_color = crate::theme::palette(ui.ctx()).text;
    let header = format_dialogue_speaker(name, age);
    let body = header.strip_prefix("~~~~").and_then(|text| text.strip_suffix("~~~~")).unwrap_or(&header);
    let mut job = egui::text::LayoutJob::default();
    let tilde_format = egui::TextFormat { font_id: font_id.clone(), color: tilde_color, ..Default::default() };
    job.append("~~~~", 0.0, tilde_format.clone());
    job.append(body, 0.0, egui::TextFormat { font_id, color: text_color, ..Default::default() });
    job.append("~~~~", 0.0, tilde_format);
    ui.vertical_centered(|ui| {
        ui.add(egui::Label::new(job).wrap());
    });
}

pub struct NodeContentContext<'a> {
    pub characters: &'a [crate::characters::Character],
    pub is_active: bool,
    pub spine_ports: &'a HashSet<u64>,
    pub lang: crate::i18n::Lang,
    pub jump_title: Option<&'a str>,
}

pub fn show_node_content(
    ui: &mut egui::Ui,
    node: &mut GraphNode,
    context: NodeContentContext<'_>,
    active_id: &mut Option<u64>,
    port_pos: &mut HashMap<(u64, u64), egui::Pos2>,
) {
    let NodeContentContext { characters, is_active, spine_ports, lang, jump_title } = context;
    let node_id = node.id;
    let width = node_width(node).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 }) * RENDER_SCALE;
    let card_center_x = node.pos[0] * RENDER_SCALE + width * 0.5;
    let color = crate::theme::palette(ui.ctx()).node_color(node.kind);
    let header_text_color = crate::theme::palette(ui.ctx()).header_text_color(node.kind);
    ui.set_min_width(width);
    ui.set_max_width(width);
    let inactive_stroke = if node.kind == NodeKind::End { crate::theme::palette(ui.ctx()).muted } else { crate::theme::palette(ui.ctx()).border };
    let stroke = egui::Stroke::new(2.0_f32 * RENDER_SCALE, if is_active { color } else { inactive_stroke });
    let response = egui::Frame::NONE
        .fill(crate::theme::palette(ui.ctx()).card)
        .corner_radius(egui::CornerRadius::same((4.0 * RENDER_SCALE) as u8))
        .stroke(egui::Stroke::NONE)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            let header_title = if node.kind == NodeKind::TitlePage {
                node.title_page.as_ref().map(|meta| meta.title.as_str()).filter(|title| !title.is_empty()).unwrap_or(&node.title)
            } else if node.title.is_empty() {
                t(lang, "node.scene")
            } else {
                &node.title
            };
            let header = egui::Frame::NONE
                .fill(color)
                .corner_radius(egui::CornerRadius { nw: (4.0 * RENDER_SCALE) as u8, ne: (4.0 * RENDER_SCALE) as u8, sw: 0, se: 0 })
                .inner_margin(egui::Margin::symmetric(
                    (8.0 * RENDER_SCALE) as i8,
                    if node.kind == NodeKind::Chapter { 0 } else { (2.5 * RENDER_SCALE) as i8 },
                ))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.set_min_width(width - 16.0);
                    ui.set_max_width(width - 16.0);
                    if node.kind == NodeKind::Chapter {
                        ui.allocate_exact_size(egui::vec2(width - 16.0, 3.0 * RENDER_SCALE), egui::Sense::hover()).0
                    } else if node.kind == NodeKind::Todo {
                        ui.allocate_exact_size(egui::vec2(width - 16.0, 16.0 * RENDER_SCALE), egui::Sense::hover()).0
                    } else {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(header_title).font(egui::FontId::proportional(12.5 * RENDER_SCALE)).color(header_text_color),
                            )
                            .halign(egui::Align::Center),
                        )
                        .rect
                    }
                });
            if node.kind == NodeKind::Todo {
                let rect = header.inner;
                let painter = ui.painter().with_clip_rect(rect);
                let stripe = crate::theme::palette(ui.ctx()).card;
                let mut x = rect.left() - rect.height();
                while x < rect.right() {
                    painter
                        .line_segment([egui::pos2(x, rect.bottom()), egui::pos2(x + rect.height(), rect.top())], egui::Stroke::new(8.0_f32, stripe));
                    x += 24.0;
                }
                let radius = 4.0 * RENDER_SCALE;
                let mut y = rect.top();
                while y < rect.top() + radius {
                    let dy = y - rect.top();
                    let inset = radius - (radius * radius - (radius - dy) * (radius - dy)).sqrt();
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(rect.left(), y), egui::pos2(rect.left() + inset, y + 1.0)),
                        0.0,
                        crate::theme::palette(ui.ctx()).card,
                    );
                    painter.rect_filled(
                        egui::Rect::from_min_max(egui::pos2(rect.right() - inset, y), egui::pos2(rect.right(), y + 1.0)),
                        0.0,
                        crate::theme::palette(ui.ctx()).card,
                    );
                    y += 1.0;
                }
                let font = egui::FontId::proportional(12.5 * RENDER_SCALE);
                let title_galley = painter.layout_no_wrap(header_title.to_string(), font, header_text_color);
                let title_rect = egui::Rect::from_min_size(rect.left_top(), title_galley.size() + egui::vec2(18.0, 4.0));
                painter.rect_filled(title_rect, egui::CornerRadius { nw: (4.0 * RENDER_SCALE) as u8, ne: 0, sw: 0, se: 0 }, color);
                painter.galley(title_rect.min + egui::vec2(6.0, 2.0), title_galley, header_text_color);
            }
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric((8.0 * RENDER_SCALE) as i8, (5.0 * RENDER_SCALE) as i8)).show(ui, |ui| {
                if node.kind == NodeKind::Chapter {
                    let title = node.title.to_uppercase();
                    let title_font = egui::FontId::proportional(20.0 * RENDER_SCALE);
                    let title_galley = ui.painter().layout_no_wrap(title, title_font, crate::theme::palette(ui.ctx()).text);
                    let banner_rect = ui.allocate_exact_size(egui::vec2(ui.available_width(), title_galley.size().y), egui::Sense::hover()).0;
                    let line_y = banner_rect.center().y;
                    let gap = 12.0;
                    let title_rect = egui::Rect::from_center_size(banner_rect.center(), title_galley.size());
                    let line_color = crate::theme::palette(ui.ctx()).border;
                    if title_rect.left() - gap > banner_rect.left() {
                        ui.painter().line_segment(
                            [egui::pos2(banner_rect.left(), line_y), egui::pos2(title_rect.left() - gap, line_y)],
                            egui::Stroke::new(1.0_f32, line_color),
                        );
                    }
                    if title_rect.right() + gap < banner_rect.right() {
                        ui.painter().line_segment(
                            [egui::pos2(title_rect.right() + gap, line_y), egui::pos2(banner_rect.right(), line_y)],
                            egui::Stroke::new(1.0_f32, line_color),
                        );
                    }
                    ui.painter().galley(title_rect.min, title_galley, crate::theme::palette(ui.ctx()).text);
                    if !node.content.trim().is_empty() {
                        ui.add_space(3.0);
                        ui.label(egui::RichText::new(&node.content).size(11.0 * RENDER_SCALE).color(crate::theme::palette(ui.ctx()).text));
                    }
                    ui.add_space(4.0);
                } else if node.kind == NodeKind::TitlePage {
                    if let Some(meta) = &node.title_page {
                        for (label, value) in
                            [("Author", &meta.author), ("Draft date", &meta.draft_date), ("Contact", &meta.contact), ("Logline", &meta.logline)]
                        {
                            if !value.trim().is_empty() {
                                ui.label(
                                    egui::RichText::new(format!("{label}: {value}"))
                                        .size(11.0 * RENDER_SCALE)
                                        .color(crate::theme::palette(ui.ctx()).text),
                                );
                            }
                        }
                    }
                } else if matches!(node.kind, NodeKind::Scene | NodeKind::Quest | NodeKind::Choice) && !node.location.trim().is_empty() {
                    egui::Frame::NONE.fill(crate::theme::palette(ui.ctx()).inset).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                        ui.label(egui::RichText::new(&node.location).size(10.5 * RENDER_SCALE).color(crate::theme::palette(ui.ctx()).text));
                    });
                }
                let text = if node.kind == NodeKind::TitlePage || node.kind == NodeKind::Chapter {
                    ""
                } else if node.content.is_empty() {
                    t(lang, "node.content_hint")
                } else {
                    &node.content
                };
                if node.kind != NodeKind::TitlePage && node.kind != NodeKind::Chapter {
                    let body_font = egui::FontId::monospace(26.0);
                    let body_color = crate::theme::palette(ui.ctx()).text;
                    if node.kind == NodeKind::Jump {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(format!("→ {}", jump_title.unwrap_or_else(|| t(lang, "option.none"))))
                                    .font(body_font.clone())
                                    .color(body_color),
                            )
                            .wrap(),
                        );
                        ui.add_space(4.0);
                    }
                    if node.kind == NodeKind::State {
                        for change in node.state_changes.iter().take(3) {
                            let character = characters
                                .iter()
                                .find(|character| character.id == change.character_id)
                                .map(|character| character.name.to_uppercase())
                                .unwrap_or_else(|| change.character_id.to_string());
                            let operation = match change.op {
                                crate::characters::StateOp::Set => "=",
                                crate::characters::StateOp::Add => "+",
                            };
                            ui.add(
                                egui::Label::new(
                                    egui::RichText::new(format!("{}: {} {}{}", character, change.key, operation, change.value))
                                        .font(body_font.clone())
                                        .color(body_color),
                                )
                                .wrap(),
                            );
                        }
                        if !node.state_changes.is_empty() {
                            ui.add_space(4.0);
                        }
                    }
                    if node.kind == NodeKind::Dialogue {
                        for index in 0..node.dialogue_line_count() {
                            if let Some(line) = node.dialogue_line(index) {
                                if let Some(character) = line.speaker_id.and_then(|id| characters.iter().find(|character| character.id == id)) {
                                    show_dialogue_speaker_header(
                                        ui,
                                        &character.name,
                                        &character.age,
                                        egui::Color32::from_rgb(character.color[0], character.color[1], character.color[2]),
                                        body_font.clone(),
                                    );
                                } else {
                                    show_dialogue_speaker_header(
                                        ui,
                                        t(lang, "dialogue.narrator"),
                                        "",
                                        crate::theme::palette(ui.ctx()).muted,
                                        body_font.clone(),
                                    );
                                }
                                ui.add(egui::Label::new(egui::RichText::new(&line.text).font(body_font.clone()).color(body_color)).wrap());
                                ui.add_space(6.0);
                            }
                        }
                    } else {
                        ui.add_sized(
                            [width - 16.0 * RENDER_SCALE, 108.0 * RENDER_SCALE],
                            egui::Label::new(egui::RichText::new(text).font(egui::FontId::monospace(26.0)).color(if node.content.is_empty() {
                                crate::theme::palette(ui.ctx()).muted
                            } else {
                                crate::theme::palette(ui.ctx()).text
                            }))
                            .wrap()
                            .halign(egui::Align::Center),
                        );
                    }
                }
            });
            let connected_outputs: Vec<_> = node.outputs.iter().filter(|port| port.target.is_some()).collect();
            if !connected_outputs.is_empty() {
                ui.add_space(5.0);
                let left = ui.min_rect().left() + 8.0;
                let right = ui.min_rect().right() - 8.0;
                let y = ui.min_rect().bottom() - 5.0;
                let branch_ports: Vec<u64> = connected_outputs.iter().filter(|port| !spine_ports.contains(&port.id)).map(|port| port.id).collect();
                let branch_start = (left + right) * 0.5 + 10.0;
                let port_count = connected_outputs.len();
                for (index, port) in connected_outputs.into_iter().enumerate() {
                    let x = if node.kind == NodeKind::TitlePage {
                        let half_span = (right - left).max(0.0) * 0.5;
                        crate::canvas_draw::distributed_port_x(card_center_x - half_span, card_center_x + half_span, index, port_count)
                    } else if spine_ports.contains(&port.id) {
                        card_center_x
                    } else if branch_ports.len() == 1 {
                        (branch_start + right) * 0.5
                    } else {
                        let branch_index = branch_ports.iter().position(|id| *id == port.id).unwrap_or(0);
                        branch_start + (right - branch_start) * branch_index as f32 / (branch_ports.len() - 1) as f32
                    };
                    let rect = egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(18.0, 18.0));
                    let response = ui.interact(rect, egui::Id::new(("output", node.id, port.id)), egui::Sense::hover()).on_hover_text(&port.label);
                    let center = rect.center();
                    port_pos.insert((node.id, port.id), center);
                    ui.painter().circle_filled(center, 4.0, color);
                    ui.painter().circle_stroke(center, 4.0, egui::Stroke::new(1.0_f32, crate::theme::palette(ui.ctx()).text));
                    if response.clicked() {
                        *active_id = Some(node_id);
                    }
                }
                ui.allocate_space(egui::vec2(width, 10.0));
            }
        });
    ui.painter().rect_stroke(response.response.rect, egui::CornerRadius::same((4.0 * RENDER_SCALE) as u8), stroke, egui::StrokeKind::Inside);
    let hit = ui.interact(response.response.rect, egui::Id::new(("node_click", "main", node_id)), egui::Sense::click());
    if hit.clicked() {
        *active_id = Some(node_id);
    }
    if hit.double_clicked() {
        *active_id = Some(node_id);
    }
}

pub fn layout_metrics() -> lorecraft_core::layout::LayoutMetrics {
    lorecraft_core::layout::LayoutMetrics { wing_width: WING_W, wing_gap: WING_GAP }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dialogue_speaker_uses_brackets_and_optional_age() {
        assert_eq!(format_dialogue_speaker("Claude", "32"), "~~~~[CLAUDE (32)]~~~~");
        assert_eq!(format_dialogue_speaker(" Claude ", " "), "~~~~[CLAUDE]~~~~");
    }
}
