use crate::graph::GraphNode;
use crate::i18n::t;
use eframe::egui;
use std::collections::HashMap;
use std::collections::HashSet;

pub type PendingWire = (u64, u64);
pub const NODE_W: f32 = 240.0;

fn pad(zoom: f32) -> f32 {
    8.0 * zoom
}

pub fn show_node_content(
    ui: &mut egui::Ui,
    node: &mut GraphNode,
    zoom: f32,
    is_active: bool,
    active_id: &mut Option<u64>,
    pending_wire: &mut Option<PendingWire>,
    port_pos: &mut HashMap<(u64, u64), egui::Pos2>,
    spine_ports: &HashSet<u64>,
    lang: crate::i18n::Lang,
) {
    let node_id = node.id;
    let width = NODE_W * zoom;
    let color = node.kind.color();
    let header_text_color = node.kind.header_text_color();
    ui.set_width(width);
    let stroke = if is_active {
        egui::Stroke::new(2.0 * zoom, color)
    } else {
        egui::Stroke::new(1.0 * zoom, egui::Color32::from_rgb(70, 74, 84))
    };
    let response = egui::Frame::none()
        .fill(egui::Color32::from_rgb(28, 30, 36))
        .rounding(egui::Rounding::same(4.0 * zoom))
        .stroke(stroke)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(width);
            egui::Frame::none()
                .fill(color)
                .rounding(egui::Rounding {
                    nw: 4.0 * zoom,
                    ne: 4.0 * zoom,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(egui::Margin::symmetric(pad(zoom), 5.0 * zoom))
                .show(ui, |ui| {
                    ui.set_width(width - 2.0 * pad(zoom));
                    let title = ui.add(
                        egui::TextEdit::singleline(&mut node.title)
                            .font(egui::FontId::proportional(14.0 * zoom))
                            .text_color(header_text_color)
                            .desired_width(f32::INFINITY)
                            .frame(false),
                    );
                    if title.clicked() || title.has_focus() {
                        *active_id = Some(node_id);
                    }
                });
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(pad(zoom), 5.0 * zoom))
                .show(ui, |ui| {
                    let content = ui.add(
                        egui::TextEdit::multiline(&mut node.content)
                            .font(egui::FontId::monospace(13.0 * zoom))
                            .text_color(egui::Color32::from_rgb(230, 234, 240))
                            .hint_text(t(lang, "node.content_hint"))
                            .desired_width(width - 2.0 * pad(zoom))
                            .desired_rows(3)
                            .frame(false),
                    );
                    if content.clicked() || content.has_focus() {
                        *active_id = Some(node_id);
                    }
                });
            let connected_outputs: Vec<_> = node.outputs.iter().filter(|port| port.target.is_some()).collect();
            if !connected_outputs.is_empty() {
                ui.add_space(5.0 * zoom);
                let left = ui.min_rect().left() + pad(zoom);
                let right = ui.min_rect().right() - pad(zoom);
                let y = ui.min_rect().bottom() - 5.0 * zoom;
                let branch_ports: Vec<u64> = connected_outputs.iter().filter(|port| !spine_ports.contains(&port.id)).map(|port| port.id).collect();
                let branch_start = (left + right) * 0.5 + 10.0 * zoom;
                for port in connected_outputs {
                    let x = if spine_ports.contains(&port.id) {
                        ui.min_rect().center().x
                    } else if branch_ports.len() == 1 {
                        (branch_start + right) * 0.5
                    } else {
                        let branch_index = branch_ports.iter().position(|id| *id == port.id).unwrap_or(0);
                        branch_start + (right - branch_start) * branch_index as f32 / (branch_ports.len() - 1) as f32
                    };
                    let rect = egui::Rect::from_center_size(
                        egui::pos2(x, y),
                        egui::vec2(18.0 * zoom, 18.0 * zoom),
                    );
                    let response = ui
                        .interact(
                            rect,
                            egui::Id::new(("output", node.id, port.id)),
                            egui::Sense::drag(),
                        )
                        .on_hover_text(&port.label);
                    let center = rect.center();
                    port_pos.insert((node.id, port.id), center);
                    ui.painter().circle_filled(center, 4.0 * zoom, color);
                    ui.painter().circle_stroke(
                        center,
                        4.0 * zoom,
                        egui::Stroke::new(1.0 * zoom, egui::Color32::WHITE),
                    );
                    if response.clicked() || response.drag_started() {
                        *active_id = Some(node_id);
                    }
                    if response.drag_started() {
                        *pending_wire = Some((node.id, port.id));
                    }
                }
                ui.allocate_space(egui::vec2(width, 10.0 * zoom));
            }
        });
    if response.response.clicked() {
        *active_id = Some(node_id);
    }
}
