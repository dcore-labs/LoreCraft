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

/// Плавная вертикальная кривая Безье сверху вниз + стрелка у входа.
pub fn draw_curve(painter: &egui::Painter, from: egui::Pos2, to: egui::Pos2, color: egui::Color32, thickness: f32) {
    if (to.x - from.x).abs() < 2.0 {
        painter.line_segment([from, to], egui::Stroke::new(thickness, color));
        draw_arrow(painter, to, color, thickness);
        return;
    }
    let dy = ((to.y - from.y).abs() * 0.5).clamp(30.0, 160.0);
    let pts = [from, egui::pos2(from.x, from.y + dy), egui::pos2(to.x, to.y - dy), to];
    let shape = egui::epaint::CubicBezierShape::from_points_stroke(pts, false, egui::Color32::TRANSPARENT, egui::Stroke::new(thickness, color));
    painter.add(shape);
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
