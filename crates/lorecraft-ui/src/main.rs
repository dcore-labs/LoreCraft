#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod app_actions;
mod app_history;
mod app_projects;
mod audio;
mod canvas;
mod canvas_draw;
mod canvas_nav;
mod characters_ui;
mod command_palette;
mod export;
mod focus;
mod fonts;
mod minimap;
pub use lorecraft_core::{characters, graph, history, layout};
mod i18n;
mod menu_ui;
mod node_ui;
mod playtest;
mod properties_ui;
mod storage;
mod story_bible;
mod templates;
mod text_nav;
mod theme;
mod timer;
mod tree;
mod ui;
mod welcome;

use app::LoreCraftApp;
use eframe::egui;

fn main() -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default().with_decorations(false).with_inner_size([1080.0, 720.0]).with_title("LoreCraft");

    if let Some(icon) = theme::load_icon() {
        viewport = viewport.with_icon(icon);
    }

    let options = eframe::NativeOptions { viewport, ..Default::default() };

    eframe::run_native(
        "LoreCraft",
        options,
        Box::new(|cc| {
            let prefs = i18n::load_prefs();
            theme::configure_theme(&cc.egui_ctx, prefs.theme);
            fonts::apply_font(&cc.egui_ctx, prefs.font);

            // Инициализация карт локалей
            i18n::_init_maps();

            Ok(Box::new(LoreCraftApp::default()))
        }),
    )
}

impl eframe::App for LoreCraftApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ui::render(self, ctx);
    }
}
