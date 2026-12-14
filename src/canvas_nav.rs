use crate::canvas::CanvasState;
use crate::graph::LoreCraftProject;
use crate::node_ui::NODE_W;
use eframe::egui;

const MIN_ZOOM: f32 = 0.4;
const MAX_ZOOM: f32 = 1.8;

pub fn center_on(
    project: &mut LoreCraftProject,
    state: &CanvasState,
    rect: egui::Rect,
    node_id: u64,
) {
    let Some(node) = project.node(node_id) else {
        return;
    };
    let (w, h) = state
        .node_rects
        .get(&node_id)
        .map(|r| {
            (
                r.width() / project.zoom.max(0.01),
                r.height() / project.zoom.max(0.01),
            )
        })
        .unwrap_or((NODE_W, 240.0));
    let local_center = rect.center() - rect.min.to_vec2();
    project.pan = [
        local_center.x - (node.pos[0] + w * 0.5) * project.zoom,
        local_center.y - (node.pos[1] + h * 0.5) * project.zoom,
    ];
}

/// Колесо мыши вокруг курсора; точка мира под курсором остаётся на месте.
pub fn handle_zoom(project: &mut LoreCraftProject, ctx: &egui::Context, rect: egui::Rect) {
    let Some(pointer) = ctx.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    if !rect.contains(pointer) {
        return;
    }
    let scroll = ctx.input(|i| i.smooth_scroll_delta.y);
    if scroll == 0.0 {
        return;
    }
    let factor = (scroll * 0.002).exp();
    let old_zoom = project.zoom;
    let new_zoom = (old_zoom * factor).clamp(MIN_ZOOM, MAX_ZOOM);
    if (new_zoom - old_zoom).abs() < f32::EPSILON {
        return;
    }
    let local = pointer - rect.min.to_vec2();
    let world = [
        (local.x - project.pan[0]) / old_zoom,
        (local.y - project.pan[1]) / old_zoom,
    ];
    project.pan = [
        local.x - world[0] * new_zoom,
        local.y - world[1] * new_zoom,
    ];
    project.zoom = new_zoom;
}

/// Space+ЛКМ (только вне текстовых полей и не над узлом), либо СКМ/ПКМ.
pub fn handle_pan(
    project: &mut LoreCraftProject,
    ctx: &egui::Context,
    rect: egui::Rect,
    state: &CanvasState,
) {
    if state.pending_wire.is_some() {
        return;
    }
    // ВАЖНО: wants_keyboard_input() нельзя вызывать внутри ctx.input(...):
    // input() держит write-lock контекста, а wants_keyboard_input() берёт
    // read-lock через memory() — тот же поток блокируется навсегда (deadlock).
    let wants_input = ctx.wants_keyboard_input();
    let (delta, space_down, primary, middle, right, pointer_pos) = ctx.input(|i| {
        (
            i.pointer.delta(),
            i.key_down(egui::Key::Space),
            i.pointer.button_down(egui::PointerButton::Primary),
            i.pointer.button_down(egui::PointerButton::Middle),
            i.pointer.button_down(egui::PointerButton::Secondary),
            i.pointer.latest_pos(),
        )
    });
    if delta == egui::Vec2::ZERO {
        return;
    }
    let over_node = pointer_pos
        .map(|p| state.node_rects.values().any(|r| r.contains(p)))
        .unwrap_or(false);
    let pan_by_space = space_down && primary && !wants_input && !over_node;
    let pan_by_button =
        (middle || right) && pointer_pos.map(|p| rect.contains(p)).unwrap_or(false);
    if pan_by_space || pan_by_button {
        project.pan[0] += delta.x;
        project.pan[1] += delta.y;
    }
}
