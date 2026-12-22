use crate::app::{LoreCraftApp, Screen};
use crate::canvas::CanvasState;
use crate::graph::{LoreCraftProject, NodeKind};
use crate::node_ui::RENDER_SCALE;
use crate::theme;
use eframe::egui;

const MINIMAP_SIZE: egui::Vec2 = egui::vec2(180.0, 120.0);
const MINIMAP_PADDING: f32 = 8.0;

/// Uniform coordinate transform between canvas world space and the minimap.
#[derive(Clone, Copy, Debug)]
pub struct MinimapTransform {
    world_bounds: egui::Rect,
    map_rect: egui::Rect,
    scale: f32,
}

impl MinimapTransform {
    pub fn new(world_bounds: egui::Rect, map_rect: egui::Rect) -> Self {
        let world_bounds = sanitize_world_bounds(world_bounds);
        let map_rect = sanitize_map_rect(map_rect);
        let scale = (map_rect.width() / world_bounds.width()).min(map_rect.height() / world_bounds.height()).max(f32::EPSILON);
        Self { world_bounds, map_rect, scale }
    }

    pub fn world_to_minimap(&self, world: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            self.map_rect.center().x + (world.x - self.world_bounds.center().x) * self.scale,
            self.map_rect.center().y + (world.y - self.world_bounds.center().y) * self.scale,
        )
    }

    pub fn minimap_to_world(&self, map: egui::Pos2) -> egui::Pos2 {
        egui::pos2(
            self.world_bounds.center().x + (map.x - self.map_rect.center().x) / self.scale,
            self.world_bounds.center().y + (map.y - self.map_rect.center().y) / self.scale,
        )
    }

    pub fn world_rect_to_minimap(&self, rect: egui::Rect) -> egui::Rect {
        egui::Rect::from_two_pos(self.world_to_minimap(rect.min), self.world_to_minimap(rect.max))
    }
}

fn sanitize_world_bounds(bounds: egui::Rect) -> egui::Rect {
    let center = if bounds.center().x.is_finite() && bounds.center().y.is_finite() { bounds.center() } else { egui::Pos2::ZERO };
    let mut size = bounds.size();
    if !size.x.is_finite() || size.x < 1.0 {
        size.x = 1.0;
    }
    if !size.y.is_finite() || size.y < 1.0 {
        size.y = 1.0;
    }
    egui::Rect::from_center_size(center, size)
}

fn sanitize_map_rect(rect: egui::Rect) -> egui::Rect {
    let center = if rect.center().x.is_finite() && rect.center().y.is_finite() { rect.center() } else { egui::Pos2::ZERO };
    let size = egui::vec2(rect.width().max(1.0), rect.height().max(1.0));
    egui::Rect::from_center_size(center, size)
}

fn node_world_rect(node: &crate::graph::GraphNode, state: &CanvasState) -> egui::Rect {
    let width = node.width.clamp(160.0, 720.0).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 }) * RENDER_SCALE;
    let height = state.node_heights.get(&node.id).copied().unwrap_or(crate::layout::DEFAULT_CARD_H) * RENDER_SCALE;
    let min = egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE);
    egui::Rect::from_min_size(min, egui::vec2(width, height))
}

pub fn project_world_bounds(project: &LoreCraftProject, state: &CanvasState) -> egui::Rect {
    let mut bounds: Option<egui::Rect> = None;
    for node in &project.nodes {
        let rect = node_world_rect(node, state);
        bounds = Some(match bounds {
            Some(current) => current.union(rect),
            None => rect,
        });
    }
    match bounds.filter(|rect| rect.is_positive() && rect.is_finite()) {
        Some(rect) => {
            let padding = (rect.size() * 0.05).max(egui::vec2(40.0, 40.0));
            rect.expand2(padding)
        }
        None => sanitize_world_bounds(state.scene_rect),
    }
}

/// Renders the bottom-right minimap overlay and handles click/drag panning.
pub fn show(app: &mut LoreCraftApp, ctx: &egui::Context, central_rect: egui::Rect, footer_rect: egui::Rect) {
    if !app.show_minimap || app.screen != Screen::Editor || app.focus_mode || !app.has_open_project || !central_rect.is_positive() {
        return;
    }
    let palette = theme::palette(ctx);
    let margin = 8.0;
    let bottom = if footer_rect.is_positive() { footer_rect.top() - margin } else { central_rect.bottom() - margin };
    let mut pos = egui::pos2(central_rect.right() - margin - MINIMAP_SIZE.x, bottom - MINIMAP_SIZE.y);
    pos.x = pos.x.max(central_rect.left() + margin);
    pos.y = pos.y.max(central_rect.top() + margin);
    let outer_rect = egui::Rect::from_min_size(pos, MINIMAP_SIZE);
    let inner_rect = outer_rect.shrink(MINIMAP_PADDING);
    let transform = MinimapTransform::new(project_world_bounds(&app.project, &app.canvas), inner_rect);

    egui::Area::new(egui::Id::new("canvas_minimap_overlay")).order(egui::Order::Foreground).fixed_pos(outer_rect.min).show(ctx, |ui| {
        let (rect, response) = ui.allocate_exact_size(MINIMAP_SIZE, egui::Sense::click_and_drag());
        let painter = ui.painter().with_clip_rect(rect);
        painter.rect_filled(rect, egui::CornerRadius::same(6), palette.panel);
        painter.rect_stroke(rect, egui::CornerRadius::same(6), egui::Stroke::new(1.0_f32, palette.border), egui::StrokeKind::Inside);

        let map_painter = ui.painter().with_clip_rect(inner_rect);
        for node in &app.project.nodes {
            let world = node_world_rect(node, &app.canvas);
            let mapped = transform.world_rect_to_minimap(world);
            let node_rect = egui::Rect::from_center_size(mapped.center(), egui::vec2(mapped.width().max(1.5), mapped.height().max(1.5)));
            map_painter.rect_filled(node_rect, egui::CornerRadius::same(1), palette.node_color(node.kind));
        }

        let viewport = transform.world_rect_to_minimap(app.canvas.scene_rect);
        let viewport_fill = egui::Color32::from_rgba_unmultiplied(palette.accent.r(), palette.accent.g(), palette.accent.b(), 32);
        map_painter.rect_filled(viewport, egui::CornerRadius::same(2), viewport_fill);
        map_painter.rect_stroke(viewport, egui::CornerRadius::same(2), egui::Stroke::new(1.5_f32, palette.accent), egui::StrokeKind::Inside);

        if response.clicked() || response.dragged() {
            if let Some(pointer) = response.interact_pointer_pos() {
                let world_center = transform.minimap_to_world(pointer);
                app.canvas.pan_center_to(world_center);
                ctx.request_repaint();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minimap_world_and_minimap_coordinates_round_trip() {
        let world_bounds = egui::Rect::from_min_max(egui::pos2(-100.0, -50.0), egui::pos2(500.0, 350.0));
        let map_rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(180.0, 120.0));
        let transform = MinimapTransform::new(world_bounds, map_rect);

        for point in [world_bounds.min, world_bounds.center(), world_bounds.max, egui::pos2(120.0, 30.0)] {
            let mapped = transform.world_to_minimap(point);
            let round_trip = transform.minimap_to_world(mapped);
            assert!((round_trip - point).length() < 1e-3, "round trip failed for {point:?}: {round_trip:?}");
        }

        let map_center = map_rect.center();
        let world = transform.minimap_to_world(map_center);
        let back = transform.world_to_minimap(world);
        assert!((back - map_center).length() < 1e-3);
    }
}
