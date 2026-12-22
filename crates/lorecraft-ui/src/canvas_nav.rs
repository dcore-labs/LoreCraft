use crate::canvas::CanvasState;
use crate::graph::LoreCraftProject;
use crate::node_ui::RENDER_SCALE;
use eframe::egui;

const CAMERA_TRANSITION_SECONDS: f64 = 0.35;

pub fn center_on(project: &mut LoreCraftProject, state: &mut CanvasState, rect: egui::Rect, node_id: u64) {
    let Some(node) = project.node(node_id) else {
        return;
    };
    let center = egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE);
    let size = state.scene_rect.size();
    state.scene_rect = egui::Rect::from_center_size(center, size);
    let zoom = rect.width() / state.scene_rect.width().max(1.0) * RENDER_SCALE;
    project.zoom = zoom.clamp(0.25, 2.0);
}

/// Computes the world-space center of a node for a smooth pan that preserves zoom.
pub fn pan_target(project: &LoreCraftProject, state: &CanvasState, node_id: u64) -> Option<egui::Pos2> {
    let node = project.node(node_id)?;
    let width = node.width.clamp(160.0, 720.0).max(if node.kind == crate::graph::NodeKind::Chapter { 320.0 } else { 0.0 });
    let height = state.node_heights.get(&node_id).copied().unwrap_or(crate::layout::DEFAULT_CARD_H);
    let min = egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE);
    let card = egui::Rect::from_min_size(min, egui::vec2(width * RENDER_SCALE, height * RENDER_SCALE));
    Some(card.center())
}

/// Computes the camera center and viewport size that frame a node with comfortable
/// margin for freehand drawing around it.
pub fn center_on_with_margin_target(
    project: &LoreCraftProject,
    state: &CanvasState,
    rect: egui::Rect,
    node_id: u64,
) -> Option<(egui::Pos2, egui::Vec2)> {
    let node = project.node(node_id)?;
    let width = node.width.clamp(160.0, 720.0) * RENDER_SCALE;
    let height = state.node_heights.get(&node_id).copied().unwrap_or(crate::layout::DEFAULT_CARD_H) * RENDER_SCALE;
    let card = egui::Rect::from_min_size(egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE), egui::vec2(width, height));
    let expanded = card.expand(180.0);
    let viewport_aspect = (rect.width() / rect.height().max(1.0)).max(0.1);
    let mut size = expanded.size();
    if size.x / size.y.max(1.0) > viewport_aspect {
        size.y = size.x / viewport_aspect;
    } else {
        size.x = size.y * viewport_aspect;
    }
    Some((expanded.center(), size))
}

/// Smooth eased camera move used when entering Drawing edit mode.
#[derive(Clone, Copy, Debug)]
pub struct CameraTransition {
    from_center: egui::Pos2,
    from_size: egui::Vec2,
    to_center: egui::Pos2,
    to_size: egui::Vec2,
    started_at: f64,
    duration: f64,
}

impl CameraTransition {
    pub fn new(from: egui::Rect, to_center: egui::Pos2, to_size: egui::Vec2, started_at: f64) -> Self {
        Self { from_center: from.center(), from_size: from.size(), to_center, to_size, started_at, duration: CAMERA_TRANSITION_SECONDS }
    }

    /// Returns the interpolated camera center and size at `now`, using smoothstep easing.
    pub fn sample(&self, now: f64) -> (egui::Pos2, egui::Vec2) {
        let raw = ((now - self.started_at) / self.duration).clamp(0.0, 1.0) as f32;
        let eased = raw * raw * (3.0 - 2.0 * raw);
        let center = self.from_center + (self.to_center - self.from_center) * eased;
        let size = self.from_size + (self.to_size - self.from_size) * eased;
        (center, size)
    }

    pub fn is_finished(&self, now: f64) -> bool {
        now - self.started_at >= self.duration - 1e-9
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::NodeKind;

    #[test]
    fn camera_transition_eases_and_interpolates_center_and_size() {
        let from = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(100.0, 100.0));
        let to_center = egui::pos2(200.0, 100.0);
        let to_size = egui::vec2(50.0, 200.0);
        let transition = CameraTransition::new(from, to_center, to_size, 10.0);

        let (start_center, start_size) = transition.sample(10.0);
        assert!((start_center - from.center()).length() < 1e-4);
        assert!((start_size - from.size()).length() < 1e-4);

        let (mid_center, mid_size) = transition.sample(10.0 + CAMERA_TRANSITION_SECONDS * 0.5);
        assert!((mid_center - egui::pos2(125.0, 75.0)).length() < 1e-3);
        assert!((mid_size - egui::vec2(75.0, 150.0)).length() < 1e-3);

        let (quarter_center, _) = transition.sample(10.0 + CAMERA_TRANSITION_SECONDS * 0.25);
        let linear_center = from.center() + (to_center - from.center()) * 0.25_f32;
        assert!((quarter_center.x - linear_center.x).abs() > 1.0, "transition should ease instead of moving linearly");

        let (end_center, end_size) = transition.sample(10.0 + CAMERA_TRANSITION_SECONDS);
        assert!((end_center - to_center).length() < 1e-4);
        assert!((end_size - to_size).length() < 1e-4);
        assert!(transition.is_finished(10.0 + CAMERA_TRANSITION_SECONDS));
        assert!(!transition.is_finished(10.0));
    }

    #[test]
    fn margin_target_centers_on_node_and_matches_viewport_aspect() {
        let mut project = LoreCraftProject::new_empty("test");
        let node_id = project.add_node(NodeKind::Drawing, "Sketch", [10.0, 20.0]);
        let node = project.node(node_id).expect("drawing node");
        let state = CanvasState::default();
        let viewport = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(800.0, 600.0));

        let (center, size) = center_on_with_margin_target(&project, &state, viewport, node_id).expect("target");

        let expected_center =
            egui::pos2((node.pos[0] + node.width * 0.5) * RENDER_SCALE, (node.pos[1] + crate::layout::DEFAULT_CARD_H * 0.5) * RENDER_SCALE);
        assert!((center - expected_center).length() < 1e-3);
        assert!((size.x / size.y - 800.0 / 600.0).abs() < 1e-3);
    }
}
