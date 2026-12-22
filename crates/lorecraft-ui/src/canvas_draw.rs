use eframe::egui;

/// Space output ports evenly across a card.
pub fn distributed_port_x(left: f32, right: f32, index: usize, count: usize) -> f32 {
    left + (right - left) * (index as f32 + 0.5) / count.max(1) as f32
}

/// Входной порт: верхний центр прямоугольника узла.
pub fn input_pos(rect: &egui::Rect) -> egui::Pos2 {
    egui::pos2(rect.center().x, rect.min.y)
}

pub fn draw_grid(painter: &egui::Painter, rect: egui::Rect, scale: f32, origin: egui::Vec2) {
    let step = (28.0 * scale).max(7.0);
    let color = crate::theme::palette(painter.ctx()).grid;
    let mut x = origin.x + ((rect.min.x - origin.x) / step).floor() * step;
    while x < rect.max.x {
        painter.vline(x, rect.y_range(), egui::Stroke::new(1.0_f32, color));
        x += step;
    }
    let mut y = origin.y + ((rect.min.y - origin.y) / step).floor() * step;
    while y < rect.max.y {
        painter.hline(rect.x_range(), y, egui::Stroke::new(1.0_f32, color));
        y += step;
    }
}

/// Build the path for a node connector. Vertically aligned ports stay on a
/// straight vertical spine link; ports on different horizontal lanes route as
/// a crisp vertical-horizontal-vertical orthogonal elbow.
pub fn orthogonal_edge_points(from: egui::Pos2, to: egui::Pos2) -> Vec<egui::Pos2> {
    if (to.x - from.x).abs() < 2.0 {
        return vec![from, to];
    }
    let mid_y = (from.y + to.y) * 0.5;
    vec![from, egui::pos2(from.x, mid_y), egui::pos2(to.x, mid_y), to]
}

/// Draw a vertical or orthogonal connector from source to target + arrow at the input.
pub fn draw_curve(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, color: egui::Color32, thickness: f32) {
    let points = orthogonal_edge_points(from, to);
    let stroke = egui::Stroke::new(thickness, color);
    for segment in points.windows(2) {
        if let [start, end] = segment {
            painter.line_segment([*start, *end], stroke);
        }
    }
    draw_arrow(painter, to, color, thickness);
}

fn draw_arrow(painter: &egui::Painter, tip: egui::Pos2, color: egui::Color32, thickness: f32) {
    let arrow_scale = thickness / 2.0;
    let left = tip + egui::vec2(-5.0 * arrow_scale, -8.0 * arrow_scale);
    let right = tip + egui::vec2(5.0 * arrow_scale, -8.0 * arrow_scale);
    painter.line_segment([tip, left], egui::Stroke::new(thickness, color));
    painter.line_segment([tip, right], egui::Stroke::new(thickness, color));
}

/// Outgoing port for attached nodes: right center of the parent card.
/// Incoming port for attached nodes: left center, or top center when the
/// connection arrives on the elevated bus for the second and later siblings.
pub fn attached_input_pos(rect: &egui::Rect, elevated: bool) -> egui::Pos2 {
    if elevated {
        input_pos(rect)
    } else {
        egui::pos2(rect.min.x, rect.center().y)
    }
}

/// Smooth horizontal curve from a parent's right port to an attached child's left port.
pub fn draw_attached_curve(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, color: egui::Color32, thickness: f32) {
    let dx = ((to.x - from.x).abs() * 0.5).clamp(24.0, 180.0);
    let pts = [from, egui::pos2(from.x + dx, from.y), egui::pos2(to.x - dx, to.y), to];
    let shape = egui::epaint::CubicBezierShape::from_points_stroke(pts, false, egui::Color32::TRANSPARENT, egui::Stroke::new(thickness, color));
    painter.add(shape);
    draw_arrow_left(painter, to, color, thickness);
}

pub fn draw_attached_bus_curve(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, _lift: f32, color: egui::Color32, thickness: f32) {
    let scale = crate::node_ui::RENDER_SCALE;
    let bus_y = to.y - 18.0 * scale;
    let exit_x = from.x + 14.0 * scale;
    let stroke = egui::Stroke::new(thickness, color);
    painter.line_segment([from, egui::pos2(exit_x, from.y)], stroke);
    painter.line_segment([egui::pos2(exit_x, from.y), egui::pos2(exit_x, bus_y)], stroke);
    painter.line_segment([egui::pos2(exit_x, bus_y), egui::pos2(to.x, bus_y)], stroke);
    painter.line_segment([egui::pos2(to.x, bus_y), to], stroke);
    draw_arrow(painter, to, color, thickness);
}

fn draw_arrow_left(painter: &egui::Painter, tip: egui::Pos2, color: egui::Color32, thickness: f32) {
    let arrow_scale = thickness / 2.0;
    let left = tip + egui::vec2(-8.0 * arrow_scale, -5.0 * arrow_scale);
    let right = tip + egui::vec2(-8.0 * arrow_scale, 5.0 * arrow_scale);
    painter.line_segment([tip, left], egui::Stroke::new(thickness, color));
    painter.line_segment([tip, right], egui::Stroke::new(thickness, color));
}

#[cfg(test)]
mod tests {
    use super::orthogonal_edge_points;
    use eframe::egui;

    #[test]
    fn aligned_vertical_edge_stays_straight() {
        let from = egui::pos2(120.0, 80.0);
        let to = egui::pos2(120.0, 260.0);
        let points = orthogonal_edge_points(from, to);
        assert_eq!(points, vec![from, to]);
    }

    #[test]
    fn offset_converging_edge_routes_orthogonally() {
        let from = egui::pos2(320.0, 180.0);
        let to = egui::pos2(120.0, 360.0);
        let points = orthogonal_edge_points(from, to);
        assert_eq!(points.len(), 4);
        assert_eq!(points.first(), Some(&from));
        assert_eq!(points.last(), Some(&to));
        let mid_y = (from.y + to.y) * 0.5;
        assert_eq!(points[1], egui::pos2(from.x, mid_y));
        assert_eq!(points[2], egui::pos2(to.x, mid_y));
        for segment in points.windows(2) {
            let dx = (segment[1].x - segment[0].x).abs();
            let dy = (segment[1].y - segment[0].y).abs();
            assert!(dx < 0.001 || dy < 0.001, "every segment must be axis-aligned");
        }
    }
}
