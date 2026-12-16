use eframe::egui;

/// Входной порт: верхний центр прямоугольника узла.
pub fn input_pos(rect: &egui::Rect) -> egui::Pos2 {
    egui::pos2(rect.center().x, rect.min.y)
}

pub fn draw_grid(painter: &egui::Painter, rect: egui::Rect, pan: [f32; 2], zoom: f32) {
    let step = 28.0 * zoom;
    if step < 6.0 {
        return;
    }
    let off_x = pan[0].rem_euclid(step);
    let off_y = pan[1].rem_euclid(step);
    let color = egui::Color32::from_rgb(38, 41, 49);
    let mut x = rect.min.x + off_x;
    while x < rect.max.x {
        painter.vline(x, rect.y_range(), egui::Stroke::new(1.0_f32, color));
        x += step;
    }
    let mut y = rect.min.y + off_y;
    while y < rect.max.y {
        painter.hline(rect.x_range(), y, egui::Stroke::new(1.0_f32, color));
        y += step;
    }
}

/// Плавная вертикальная кривая Безье сверху вниз + стрелка у входа.
pub fn draw_curve(
    painter: &egui::Painter,
    from: egui::Pos2,
    to: egui::Pos2,
    color: egui::Color32,
    thickness: f32,
) {
    if (to.x - from.x).abs() < 2.0 {
        painter.line_segment([from, to], egui::Stroke::new(thickness, color));
        draw_arrow(painter, to, color, thickness);
        return;
    }
    let dy = ((to.y - from.y).abs() * 0.5).clamp(30.0, 160.0);
    let pts = [
        from,
        egui::pos2(from.x, from.y + dy),
        egui::pos2(to.x, to.y - dy),
        to,
    ];
    let shape = egui::epaint::CubicBezierShape::from_points_stroke(
        pts,
        false,
        egui::Color32::TRANSPARENT,
        egui::Stroke::new(thickness, color),
    );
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
