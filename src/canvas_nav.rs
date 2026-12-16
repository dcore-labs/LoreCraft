use crate::canvas::CanvasState;
use crate::graph::LoreCraftProject;
use crate::node_ui::RENDER_SCALE;
use eframe::egui;

pub fn center_on(
    project: &mut LoreCraftProject,
    state: &mut CanvasState,
    rect: egui::Rect,
    node_id: u64,
) {
    let Some(node) = project.node(node_id) else {
        return;
    };
    let center = egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE);
    let size = state.scene_rect.size();
    state.scene_rect = egui::Rect::from_center_size(center, size);
    let zoom = rect.width() / state.scene_rect.width().max(1.0) * RENDER_SCALE;
    project.zoom = zoom.clamp(0.25, 2.0);
}
