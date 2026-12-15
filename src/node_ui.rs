use crate::graph::{GraphNode, NodeKind};
use crate::i18n::t;
use eframe::egui;
use std::collections::HashMap;

/// Действия, которые узел не может выполнить сам (нужен доступ ко всему проекту).
pub enum NodeAction {
    Branch(u64),
    AddOutput(u64),
}

/// Состояние перетаскиваемого провода: (узел-источник, порт).
pub type PendingWire = (u64, u64);

pub const NODE_W: f32 = 290.0;

fn pad(zoom: f32) -> f32 {
    (8.0 * zoom).clamp(4.0, 20.0)
}

/// Отрисовывает один узел внутри уже созданного `Area` (вызывать из замыкания Area).
/// Возвращает действия и координаты ручек выходов (экранные, посредине правого края ручки).
pub fn show_node_content(
    ui: &mut egui::Ui,
    node: &mut GraphNode,
    zoom: f32,
    is_active: bool,
    active_id: &mut Option<u64>,
    pending_wire: &mut Option<PendingWire>,
    port_pos: &mut HashMap<(u64, u64), egui::Pos2>,
    lang: crate::i18n::Lang,
) -> Vec<NodeAction> {
    let mut actions = Vec::new();
    let node_id = node.id;
    let width = NODE_W * zoom;
    let color = node.kind.clone().color();
    ui.set_width(width);
    ui.set_min_width(width);

    let frame_fill = egui::Color32::from_rgb(28, 30, 36);
    let stroke = if is_active {
        egui::Stroke::new(2.0_f32, color)
    } else {
        egui::Stroke::new(1.0_f32, egui::Color32::from_rgb(70, 74, 84))
    };

    egui::Frame::none()
        .fill(frame_fill)
        .rounding(egui::Rounding::same(8.0))
        .stroke(stroke)
        .inner_margin(egui::Margin::ZERO)
        .show(ui, |ui| {
            ui.set_width(width);
            // --- Цветная шапка: ручка перетаскивания + тип узла + заголовок ---
            let heading = egui::Frame::none()
                .fill(color)
                .rounding(egui::Rounding {
                    nw: 8.0,
                    ne: 8.0,
                    sw: 0.0,
                    se: 0.0,
                })
                .inner_margin(egui::Margin::symmetric(pad(zoom), 4.0 * zoom))
                .show(ui, |ui| {
                    ui.set_min_width(width);
                    ui.set_width(width);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0 * zoom;
                        let grip = ui.add(
                            egui::Label::new(egui::RichText::new("::").color(egui::Color32::WHITE))
                                .sense(egui::Sense::drag()),
                        );
                        if grip.dragged() || grip.clicked() {
                            *active_id = Some(node_id);
                        }
                        if grip.dragged() {
                            let d = grip.drag_delta() / zoom;
                            node.pos[0] += d.x;
                            node.pos[1] += d.y;
                        }
                        let combo = egui::ComboBox::from_id_salt(("kind", node.id))
                            .selected_text(node.kind.clone().label(lang))
                            .width(72.0 * zoom)
                            .show_ui(ui, |ui| {
                                for kind in NodeKind::ALL {
                                    ui.selectable_value(
                                        &mut node.kind,
                                        kind.clone(),
                                        kind.label(lang),
                                    );
                                }
                            });
                        if combo.response.clicked() {
                            *active_id = Some(node_id);
                        }
                        let title = ui.add(
                            egui::TextEdit::singleline(&mut node.title)
                                .font(egui::FontId::proportional(14.0 * zoom))
                                .desired_width(width * 0.42)
                                .frame(false),
                        );
                        if title.has_focus() || title.clicked() {
                            *active_id = Some(node_id);
                        }
                    });
                });
            let _ = heading;

            // --- Текст узла ---
            ui.add_space(2.0);
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(pad(zoom), 2.0))
                .show(ui, |ui| {
                    let content = ui.add(
                        egui::TextEdit::multiline(&mut node.content)
                            .font(egui::FontId::monospace(13.0 * zoom))
                            .hint_text(t(lang, "node.content_hint"))
                            .desired_width(width - 2.0 * pad(zoom))
                            .desired_rows(5)
                            .frame(false),
                    );
                    if content.has_focus() || content.clicked() {
                        *active_id = Some(node_id);
                    }
                });

            // --- Выходы снизу ---
            egui::Frame::none()
                .inner_margin(egui::Margin::symmetric(pad(zoom), 4.0 * zoom))
                .show(ui, |ui| {
                    let mut remove_idx: Option<usize> = None;
                    for (i, port) in node.outputs.iter_mut().enumerate() {
                        ui.horizontal(|ui| {
                            let handle =
                                ui.add(egui::Button::new("").small().sense(egui::Sense::drag()));
                            port_pos.insert((node.id, port.id), handle.rect.center());
                            ui.painter()
                                .circle_filled(handle.rect.center(), 4.0 * zoom, color);
                            ui.painter().circle_stroke(
                                handle.rect.center(),
                                4.0 * zoom,
                                egui::Stroke::new(1.0_f32, egui::Color32::WHITE),
                            );
                            if handle.drag_started() || handle.clicked() {
                                *active_id = Some(node_id);
                            }
                            if handle.drag_started() {
                                *pending_wire = Some((node.id, port.id));
                            }
                            let label = ui.add(
                                egui::TextEdit::singleline(&mut port.label)
                                    .font(egui::FontId::proportional(12.0 * zoom))
                                    .desired_width(width * 0.45)
                                    .frame(false),
                            );
                            if label.has_focus() || label.clicked() {
                                *active_id = Some(node_id);
                            }
                            if port.target.is_some() {
                                ui.label(
                                    egui::RichText::new("-> node")
                                        .small()
                                        .color(egui::Color32::GRAY),
                                );
                            }
                            if ui.small_button("×").clicked() {
                                *active_id = Some(node_id);
                                remove_idx = Some(i);
                            }
                        });
                    }
                    if let Some(i) = remove_idx {
                        node.outputs.remove(i);
                    }
                    ui.horizontal(|ui| {
                        if ui
                            .button(egui::RichText::new(t(lang, "node.add_branch")).strong())
                            .clicked()
                        {
                            *active_id = Some(node_id);
                            actions.push(NodeAction::Branch(node.id));
                        }
                        if ui.small_button(t(lang, "node.add_port")).clicked() {
                            *active_id = Some(node_id);
                            actions.push(NodeAction::AddOutput(node.id));
                        }
                    });
                });
        });
    actions
}
