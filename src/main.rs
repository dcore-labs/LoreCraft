mod app;
mod fonts;
mod storage;
mod templates;
mod timer;
mod ui;

use app::LoreCraftApp;
use eframe::egui;
use fonts::AppFont;

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1000.0, 680.0])
            .with_title("LoreCraft"),
        ..Default::default()
    };

    eframe::run_native(
        "LoreCraft",
        options,
        Box::new(|cc| {
            configure_dark_theme(&cc.egui_ctx);
            fonts::apply_font(&cc.egui_ctx, AppFont::JetBrainsMono);
            Ok(Box::new(LoreCraftApp::default()))
        }),
    )
}

fn configure_dark_theme(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = egui::Color32::from_rgb(24, 26, 31);
    visuals.window_fill = egui::Color32::from_rgb(24, 26, 31);
    ctx.set_visuals(visuals);
}

impl eframe::App for LoreCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ui::render(self, ctx);
    }
}
