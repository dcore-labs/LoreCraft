use crate::graph::{GraphNode, NodeKind};
use crate::i18n::t;
use eframe::egui;
use std::collections::HashMap;
use std::collections::HashSet;

pub const RENDER_SCALE: f32 = 2.0;
pub const WING_W: f32 = 176.0;
pub const WING_GAP: f32 = 8.0;

pub fn show_wing(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    title: &str,
    text: &str,
    color: egui::Color32,
    active_id: &mut Option<u64>,
    node_id: u64,
    kind_tag: &'static str,
    double_clicked: &mut Option<u64>,
) -> egui::Rect {
    let wing_stroke = egui::Stroke::new(RENDER_SCALE, egui::Color32::from_rgb(70, 74, 84));
    let response = ui.allocate_new_ui(egui::UiBuilder::new().max_rect(rect), |ui| {
        egui::Frame::NONE.fill(egui::Color32::from_rgb(28, 30, 36)).stroke(egui::Stroke::NONE).show(ui, |ui| {
            ui.set_min_width(rect.width());
            ui.set_max_width(rect.width());
            egui::Frame::NONE.fill(color).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.label(egui::RichText::new(title).font(egui::FontId::proportional(12.0 * RENDER_SCALE)).color(egui::Color32::from_rgb(18, 20, 24)));
            });
            ui.add_space(4.0 * RENDER_SCALE);
            ui.add(
                egui::Label::new(
                    egui::RichText::new(if text.is_empty() { " " } else { text })
                        .font(egui::FontId::monospace(22.0))
                        .color(egui::Color32::from_rgb(230, 234, 240)),
                )
                .wrap(),
            );
        });
    });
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

pub fn show_node_content(
    ui: &mut egui::Ui,
    node: &mut GraphNode,
    is_active: bool,
    active_id: &mut Option<u64>,
    port_pos: &mut HashMap<(u64, u64), egui::Pos2>,
    spine_ports: &HashSet<u64>,
    lang: crate::i18n::Lang,
) {
    let node_id = node.id;
    let width = node_width(node) * RENDER_SCALE;
    let color = node.kind.color();
    let header_text_color = node.kind.header_text_color();
    ui.set_min_width(width);
    ui.set_max_width(width);
    let stroke = egui::Stroke::new(2.0_f32 * RENDER_SCALE, if is_active { color } else { egui::Color32::from_rgb(56, 60, 70) });
    let response = egui::Frame::NONE
        .fill(egui::Color32::from_rgb(28, 30, 36))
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
                .inner_margin(egui::Margin::symmetric((8.0 * RENDER_SCALE) as i8, (2.5 * RENDER_SCALE) as i8))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.set_min_width(width - 16.0);
                    ui.set_max_width(width - 16.0);
                    if node.kind == NodeKind::Todo {
                        ui.allocate_exact_size(egui::vec2(width - 16.0, 16.0 * RENDER_SCALE), egui::Sense::hover()).0
                    } else {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(header_title).font(egui::FontId::proportional(12.5 * RENDER_SCALE)).color(header_text_color),
                            )
                            .halign(egui::Align::Center),
                        ).rect
                    }
                });
            if node.kind == NodeKind::Todo {
                let rect = header.inner;
                let painter = ui.painter().with_clip_rect(rect);
                let stripe = egui::Color32::from_rgb(28, 30, 36);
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
                    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.left(), y), egui::pos2(rect.left() + inset, y + 1.0)), 0.0, egui::Color32::from_rgb(28, 30, 36));
                    painter.rect_filled(egui::Rect::from_min_max(egui::pos2(rect.right() - inset, y), egui::pos2(rect.right(), y + 1.0)), 0.0, egui::Color32::from_rgb(28, 30, 36));
                    y += 1.0;
                }
                let font = egui::FontId::proportional(12.5 * RENDER_SCALE);
                let title_galley = painter.layout_no_wrap(header_title.to_string(), font, header_text_color);
                let title_rect = egui::Rect::from_min_size(
                    egui::pos2(rect.left() + 10.0, rect.center().y - (title_galley.size().y + 4.0) * 0.5),
                    title_galley.size() + egui::vec2(12.0, 4.0),
                );
                painter.rect_filled(title_rect, egui::CornerRadius::same(5), color);
                painter.galley(title_rect.min + egui::vec2(6.0, 2.0), title_galley, header_text_color);
            }
            egui::Frame::NONE.inner_margin(egui::Margin::symmetric((8.0 * RENDER_SCALE) as i8, (5.0 * RENDER_SCALE) as i8)).show(ui, |ui| {
                if node.kind == NodeKind::TitlePage {
                    if let Some(meta) = &node.title_page {
                        for (label, value) in
                            [("Author", &meta.author), ("Draft date", &meta.draft_date), ("Contact", &meta.contact), ("Logline", &meta.logline)]
                        {
                            if !value.trim().is_empty() {
                                ui.label(
                                    egui::RichText::new(format!("{label}: {value}"))
                                        .size(11.0 * RENDER_SCALE)
                                        .color(egui::Color32::from_rgb(214, 220, 230)),
                                );
                            }
                        }
                    }
                } else if matches!(node.kind, NodeKind::Scene | NodeKind::Quest | NodeKind::Dialogue) && !node.location.trim().is_empty() {
                    egui::Frame::NONE.fill(egui::Color32::from_rgb(36, 40, 49)).inner_margin(egui::Margin::symmetric(6, 2)).show(ui, |ui| {
                        ui.label(egui::RichText::new(&node.location).size(10.5 * RENDER_SCALE).color(egui::Color32::from_rgb(196, 204, 218)));
                    });
                }
                let text = if node.kind == NodeKind::TitlePage {
                    ""
                } else if node.content.is_empty() {
                    t(lang, "node.content_hint")
                } else {
                    &node.content
                };
                if node.kind != NodeKind::TitlePage {
                    ui.add_sized(
                        [width - 16.0 * RENDER_SCALE, 108.0 * RENDER_SCALE],
                        egui::Label::new(egui::RichText::new(text).font(egui::FontId::monospace(26.0)).color(if node.content.is_empty() {
                            egui::Color32::GRAY
                        } else {
                            egui::Color32::from_rgb(230, 234, 240)
                        }))
                        .wrap()
                        .halign(egui::Align::Center),
                    );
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
                for port in connected_outputs {
                    let x = if spine_ports.contains(&port.id) {
                        ui.min_rect().center().x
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
                    ui.painter().circle_stroke(center, 4.0, egui::Stroke::new(1.0_f32, egui::Color32::WHITE));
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
