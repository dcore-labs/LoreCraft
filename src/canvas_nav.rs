use crate::canvas::CanvasState;
use crate::graph::LoreCraftProject;
use crate::node_ui::NODE_W;
use eframe::egui;

pub fn center_on(
    project: &mut LoreCraftProject,
    state: &CanvasState,
    rect: egui::Rect,
    node_id: u64,
) {
    let Some(node) = project.node(node_id) else {
        return;
    };
    let w = NODE_W;
    let h = state.node_heights.get(&node_id).copied().unwrap_or(240.0);
    let local_center = rect.center() - rect.min.to_vec2();
    project.pan = [
        local_center.x - (node.pos[0] + w * 0.5) * project.zoom,
        local_center.y - (node.pos[1] + h * 0.5) * project.zoom,
    ];
}

/// Колесо мыши вокруг курсора; точка мира под курсором остаётся на месте.
pub fn handle_zoom(
    project: &mut LoreCraftProject,
    state: &mut CanvasState,
    ctx: &egui::Context,
    rect: egui::Rect,
) {
    let Some(pointer) = ctx.input(|i| i.pointer.latest_pos()) else {
        return;
    };
    if !rect.contains(pointer) {
        return;
    }
    let scroll = ctx.input(|i| {
        let raw = i.raw_scroll_delta.y;
        if raw != 0.0 {
            raw
        } else {
            i.smooth_scroll_delta.y
        }
    });
    if scroll == 0.0 {
        return;
    }
    state.zoom_accum += scroll;
    const STEPS: [f32; 13] = [0.25, 0.35, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0, 1.15, 1.3, 1.5, 1.75, 2.0];
    const THRESHOLD: f32 = 40.0;
    if state.zoom_accum.abs() < THRESHOLD {
        return;
    }
    let direction = state.zoom_accum.signum();
    state.zoom_accum = 0.0;
    let old_zoom = project.zoom;
    let next = if direction > 0.0 {
        STEPS
            .iter()
            .copied()
            .find(|step| *step > old_zoom + 0.001)
            .unwrap_or(*STEPS.last().unwrap())
    } else {
        STEPS
            .iter()
            .rev()
            .copied()
            .find(|step| *step < old_zoom - 0.001)
            .unwrap_or(STEPS[0])
    };
    let new_zoom = next;
    if (new_zoom - old_zoom).abs() < f32::EPSILON {
        return;
    }
    let local = pointer - rect.min.to_vec2();
    let world = [
        (local.x - project.pan[0]) / old_zoom,
        (local.y - project.pan[1]) / old_zoom,
    ];
    project.pan = [local.x - world[0] * new_zoom, local.y - world[1] * new_zoom];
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
    let pan_by_space = space_down && primary && !wants_input;
    let pan_by_button = (middle || right) && pointer_pos.map(|p| rect.contains(p)).unwrap_or(false);
    if pan_by_space || pan_by_button {
        project.pan[0] += delta.x;
        project.pan[1] += delta.y;
    }
}
