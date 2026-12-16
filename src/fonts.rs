use eframe::egui;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AppFont {
    JetBrainsMono,
    PtMono,
    CourierPrime,
}

impl AppFont {
    pub fn label(self) -> &'static str {
        match self {
            AppFont::JetBrainsMono => "JetBrains Mono",
            AppFont::PtMono => "PT Mono",
            AppFont::CourierPrime => "Courier Prime",
        }
    }

    fn key(self) -> &'static str {
        match self {
            AppFont::JetBrainsMono => "jetbrains_mono",
            AppFont::PtMono => "pt_mono",
            AppFont::CourierPrime => "courier_prime",
        }
    }

    pub fn next(self) -> Self {
        match self {
            AppFont::JetBrainsMono => AppFont::PtMono,
            AppFont::PtMono => AppFont::CourierPrime,
            AppFont::CourierPrime => AppFont::JetBrainsMono,
        }
    }
}

pub fn apply_font(ctx: &egui::Context, active: AppFont) {
    let mut fonts = egui::FontDefinitions::default();

    fonts.font_data.insert(
        "jetbrains_mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/JetBrainsMono-Regular.ttf"))
            .into(),
    );
    fonts.font_data.insert(
        "pt_mono".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/PTMono-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "courier_prime".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/CourierPrime-Regular.ttf"))
            .into(),
    );

    let key = active.key().to_owned();
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
        list.insert(0, key.clone());
        if active != AppFont::PtMono {
            list.insert(1, "pt_mono".to_owned());
        }
    }
    if let Some(list) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
        list.insert(0, key);
        if active != AppFont::PtMono {
            list.insert(1, "pt_mono".to_owned());
        }
    }

    ctx.set_fonts(fonts);
}
