use eframe::egui;
use image::imageops::FilterType;

pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 128, 255);
pub const CANVAS_BG: egui::Color32 = egui::Color32::from_rgb(20, 22, 26);
pub const PANEL_BG: egui::Color32 = egui::Color32::from_rgb(27, 30, 36);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(42, 46, 55);

pub fn configure_dark_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = PANEL_BG;
    visuals.window_fill = PANEL_BG;
    visuals.faint_bg_color = PANEL_BG;
    visuals.extreme_bg_color = CANVAS_BG;
    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, egui::Color32::WHITE);
    visuals.hyperlink_color = ACCENT;
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, BORDER);
    ctx.set_visuals(visuals);
}

pub fn load_icon() -> Option<egui::IconData> {
    let bytes = include_bytes!("../../../assets/icons/mascot.png");
    let img = image::load_from_memory(bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(egui::IconData { rgba: img.into_raw(), width, height })
}

pub fn load_mascot_texture(ctx: &egui::Context) -> Option<egui::TextureHandle> {
    let bytes = include_bytes!("../../../assets/icons/mascot.png");
    let img = image::load_from_memory(bytes).ok()?;
    // Ресайз до 256x256 с фильтром Lanczos3 для четкости
    let resized = img.resize_exact(256, 256, FilterType::Lanczos3);
    let size = [resized.width() as usize, resized.height() as usize];
    let pixels = resized.into_rgba8().into_raw();
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, &pixels);
    Some(ctx.load_texture("mascot_logo", color_image, egui::TextureOptions::LINEAR))
}

use eframe::egui::Color32;
use lorecraft_core::graph::NodeKind;

pub fn node_color(kind: NodeKind) -> Color32 {
    match kind {
        NodeKind::TitlePage => Color32::from_rgb(200, 205, 214),
        NodeKind::Todo => Color32::from_rgb(245, 196, 48),
        NodeKind::Scene => Color32::from_rgb(0, 128, 255),
        NodeKind::Quest => Color32::from_rgb(0, 196, 154),
        NodeKind::Choice => Color32::from_rgb(155, 107, 255),
        NodeKind::Option => Color32::from_rgb(112, 132, 232),
        NodeKind::Lore => Color32::from_rgb(229, 169, 60),
        NodeKind::End => Color32::from_rgb(14, 15, 18),
        NodeKind::State => Color32::from_rgb(232, 114, 72),
        NodeKind::Chapter => Color32::from_rgb(78, 96, 178),
        NodeKind::Dialogue => Color32::from_rgb(74, 168, 192),
        NodeKind::Jump => Color32::from_rgb(94, 106, 130),
    }
}

pub fn header_text_color(kind: NodeKind) -> Color32 {
    match kind {
        NodeKind::Scene | NodeKind::Choice | NodeKind::Option | NodeKind::State | NodeKind::Chapter | NodeKind::Jump => Color32::WHITE,
        NodeKind::TitlePage | NodeKind::Todo | NodeKind::Quest | NodeKind::Lore | NodeKind::Dialogue => Color32::from_rgb(18, 20, 24),
        NodeKind::End => Color32::WHITE,
    }
}
