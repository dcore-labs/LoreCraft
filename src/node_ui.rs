use crate::graph::GraphNode;
use crate::i18n::t;
use eframe::egui;
use std::collections::HashMap;
use std::collections::HashSet;

pub const RENDER_SCALE: f32 = 2.0;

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
    let stroke = if is_active {
        egui::Stroke::new(2.0_f32 * RENDER_SCALE, color)
    } else {
        egui::Stroke::new(1.0_f32 * RENDER_SCALE, egui::Color32::from_rgb(70, 74, 84))
    };
    let response = egui::Frame::NONE
        .fill(egui::Color32::from_rgb(28, 30, 36))
        .corner_radius(egui::CornerRadius::same((4.0 * RENDER_SCALE) as u8))
        .stroke(stroke)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            egui::Frame::NONE
                .fill(color)
                .corner_radius(egui::CornerRadius {
                    nw: (4.0 * RENDER_SCALE) as u8,
                    ne: (4.0 * RENDER_SCALE) as u8,
                    sw: 0,
                    se: 0,
                })
                .inner_margin(egui::Margin::symmetric(
                    (8.0 * RENDER_SCALE) as i8,
                    (2.5 * RENDER_SCALE) as i8,
                ))
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    ui.spacing_mut().interact_size.y = 0.0;
                    ui.set_min_width(width - 16.0);
                    ui.set_max_width(width - 16.0);
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(if node.title.is_empty() {
                                t(lang, "node.scene")
                            } else {
                                &node.title
                            })
                            .font(egui::FontId::proportional(12.5 * RENDER_SCALE))
                            .color(header_text_color),
                        )
                        .halign(egui::Align::Center),
                    );
                });
            egui::Frame::NONE
                .inner_margin(egui::Margin::symmetric(
                    (8.0 * RENDER_SCALE) as i8,
                    (5.0 * RENDER_SCALE) as i8,
                ))
                .show(ui, |ui| {
                    let text = if node.content.is_empty() {
                        t(lang, "node.content_hint")
                    } else {
                        &node.content
                    };
                    ui.add_sized(
                        [width - 16.0 * RENDER_SCALE, 108.0 * RENDER_SCALE],
                        egui::Label::new(
                            egui::RichText::new(text)
                                .font(egui::FontId::monospace(26.0))
                                .color(if node.content.is_empty() {
                                    egui::Color32::GRAY
                                } else {
                                    egui::Color32::from_rgb(230, 234, 240)
                                }),
                        )
                        .wrap()
                        .halign(egui::Align::Center),
                    );
                });
            let connected_outputs: Vec<_> = node
                .outputs
                .iter()
                .filter(|port| port.target.is_some())
                .collect();
            if !connected_outputs.is_empty() {
                ui.add_space(5.0);
                let left = ui.min_rect().left() + 8.0;
                let right = ui.min_rect().right() - 8.0;
                let y = ui.min_rect().bottom() - 5.0;
                let branch_ports: Vec<u64> = connected_outputs
                    .iter()
                    .filter(|port| !spine_ports.contains(&port.id))
                    .map(|port| port.id)
                    .collect();
                let branch_start = (left + right) * 0.5 + 10.0;
                for port in connected_outputs {
                    let x = if spine_ports.contains(&port.id) {
                        ui.min_rect().center().x
                    } else if branch_ports.len() == 1 {
                        (branch_start + right) * 0.5
                    } else {
                        let branch_index = branch_ports
                            .iter()
                            .position(|id| *id == port.id)
                            .unwrap_or(0);
                        branch_start
                            + (right - branch_start) * branch_index as f32
                                / (branch_ports.len() - 1) as f32
                    };
                    let rect =
                        egui::Rect::from_center_size(egui::pos2(x, y), egui::vec2(18.0, 18.0));
                    let response = ui
                        .interact(
                            rect,
                            egui::Id::new(("output", node.id, port.id)),
                            egui::Sense::hover(),
                        )
                        .on_hover_text(&port.label);
                    let center = rect.center();
                    port_pos.insert((node.id, port.id), center);
                    ui.painter().circle_filled(center, 4.0, color);
                    ui.painter().circle_stroke(
                        center,
                        4.0,
                        egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                    );
                    if response.clicked() {
                        *active_id = Some(node_id);
                    }
                }
                ui.allocate_space(egui::vec2(width, 10.0));
            }
        });
    if response.response.clicked() {
        *active_id = Some(node_id);
    }
}
