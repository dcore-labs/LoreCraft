use crate::canvas_draw::{draw_curve, draw_grid, input_pos};
use crate::canvas_nav::{center_on, handle_pan, handle_zoom};
use crate::graph::LoreCraftProject;
use crate::node_ui::{show_node_content, NodeAction, PendingWire, NODE_W};
use crate::theme;
use eframe::egui;
use std::collections::HashMap;

#[derive(Default)]
pub struct CanvasState {
    pub pending_wire: Option<PendingWire>,
    /// Координаты выходов прошлого кадра: (узел, порт) -> экранная точка.
    pub port_pos: HashMap<(u64, u64), egui::Pos2>,
    /// Прямоугольники узлов прошлого кадра.
    pub node_rects: HashMap<u64, egui::Rect>,
    pub pending_add: bool,
    pub pending_center_active: bool,
    pub pending_center_id: Option<u64>,
}

fn world_to_screen(origin: egui::Pos2, pan: [f32; 2], zoom: f32, pos: [f32; 2]) -> egui::Pos2 {
    egui::pos2(
        origin.x + pan[0] + pos[0] * zoom,
        origin.y + pan[1] + pos[1] * zoom,
    )
}

pub fn show(
    ui: &mut egui::Ui,
    project: &mut LoreCraftProject,
    state: &mut CanvasState,
    active_id: &mut Option<u64>,
    lang: crate::i18n::Lang,
) {
    let rect = ui.max_rect();
    let origin = rect.min;
    let ctx = ui.ctx().clone();
    // Страховка от битого zoom/pan (NaN из файла): деление и Area с NaN ломают layout.
    if !project.zoom.is_finite() || project.zoom <= 0.0 {
        project.zoom = 1.0;
    }
    if !project.pan[0].is_finite() || !project.pan[1].is_finite() {
        project.pan = [0.0, 0.0];
    }

    // --- Отложенные команды с верхней панели / дерева ---
    if state.pending_add {
        state.pending_add = false;
        let local_center = rect.center() - rect.min.to_vec2();
        let wx = (local_center.x - project.pan[0]) / project.zoom - NODE_W * 0.5;
        let wy = (local_center.y - project.pan[1]) / project.zoom - 120.0;
        let title = format!(
            "{} {}",
            crate::i18n::t(lang, "node.scene"),
            project.nodes.len() + 1
        );
        let id = project.add_node(crate::graph::NodeKind::Scene, &title, [wx, wy]);
        *active_id = Some(id);
        state.pending_center_id = Some(id);
    }
    if state.pending_center_active {
        state.pending_center_active = false;
        project.zoom = 1.0;
        if let Some(id) = *active_id {
            center_on(project, state, rect, id);
        }
    }
    if let Some(id) = state.pending_center_id.take() {
        center_on(project, state, rect, id);
    }

    handle_zoom(project, &ctx, rect);
    handle_pan(project, &ctx, rect, state);

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.pending_wire = None;
    }

    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, 0.0, theme::CANVAS_BG);
    draw_grid(&painter, rect, project.pan, project.zoom);

    // --- Связи прошлого кадра (позиции ручек ещё не известны до рендера узлов) ---
    let mut connections: Vec<(egui::Pos2, egui::Pos2, egui::Color32)> = Vec::new();
    for n in &project.nodes {
        for p in &n.outputs {
            let (Some(from), Some(to_id)) = (state.port_pos.get(&(n.id, p.id)), p.target) else {
                continue;
            };
            if let Some(target_rect) = state.node_rects.get(&to_id) {
                connections.push((*from, input_pos(target_rect), n.kind.clone().color()));
            }
        }
    }
    for (from, to, color) in connections {
        draw_curve(&painter, from, to, color);
    }

    // --- Узлы ---
    let mut fresh_ports: HashMap<(u64, u64), egui::Pos2> = HashMap::new();
    let mut fresh_rects: HashMap<u64, egui::Rect> = HashMap::new();
    let mut actions: Vec<NodeAction> = Vec::new();
    let zoom = project.zoom;
    for idx in 0..project.nodes.len() {
        let node_id = project.nodes[idx].id;
        let screen_pos = world_to_screen(origin, project.pan, zoom, project.nodes[idx].pos);
        let is_active = *active_id == Some(node_id);
        let area = egui::Area::new(egui::Id::new(("node", node_id)))
            .fixed_pos(screen_pos)
            .movable(false)
            .constrain(false)
            .order(egui::Order::Middle)
            .show(ui.ctx(), |ui| {
                ui.set_clip_rect(rect);
                let node = &mut project.nodes[idx];
                let acts = show_node_content(
                    ui,
                    node,
                    zoom,
                    is_active,
                    active_id,
                    &mut state.pending_wire,
                    &mut fresh_ports,
                    lang,
                );
                actions.extend(acts);
            });
        fresh_rects.insert(node_id, area.response.rect);
        if area.response.clicked() || area.response.dragged() {
            *active_id = Some(node_id);
        }
    }

    // --- Применить действия узлов ---
    for action in actions {
        match action {
            NodeAction::Branch(src) => {
                let below = fresh_rects
                    .get(&src)
                    .map(|r| r.height() / zoom + 50.0)
                    .unwrap_or(300.0);
                if let Some(new_id) = project.add_branch(
                    src,
                    below,
                    if lang == crate::i18n::Lang::En {
                        "Branch"
                    } else {
                        "Ветка"
                    },
                    crate::i18n::t(lang, "node.scene"),
                ) {
                    *active_id = Some(new_id);
                }
            }
            NodeAction::AddOutput(src) => {
                project.add_output(src);
            }
        }
    }

    state.port_pos = fresh_ports;
    state.node_rects = fresh_rects;

    // --- Завершение перетаскивания провода ---
    let released = ctx.input(|i| i.pointer.primary_released());
    if released {
        if let Some((src_id, port_id)) = state.pending_wire.take() {
            if let Some(pointer) = ctx.input(|i| i.pointer.latest_pos()) {
                let mut found: Option<u64> = None;
                for (tid, trect) in &state.node_rects {
                    if *tid != src_id && input_pos(trect).distance(pointer) < 22.0 {
                        found = Some(*tid);
                        break;
                    }
                }
                if let Some(tid) = found {
                    project.connect(src_id, port_id, tid);
                }
            }
        }
    }

    // --- Маркеры входов и превью провода (поверх всего) ---
    let fg = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("canvas_overlay"),
        ))
        .with_clip_rect(rect);
    for n in &project.nodes {
        if let Some(r) = state.node_rects.get(&n.id) {
            let c = input_pos(r);
            fg.circle_filled(c, 6.0, egui::Color32::from_rgb(20, 22, 27));
            fg.circle_stroke(c, 6.0, egui::Stroke::new(2.0_f32, n.kind.clone().color()));
        }
    }
    if let Some((src_id, port_id)) = state.pending_wire {
        if let (Some(from), Some(pointer)) = (
            state.port_pos.get(&(src_id, port_id)).copied(),
            ctx.input(|i| i.pointer.latest_pos()),
        ) {
            draw_curve(&fg, from, pointer, egui::Color32::WHITE);
        }
    }
}
