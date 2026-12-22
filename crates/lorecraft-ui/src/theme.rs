use eframe::egui;
use image::imageops::FilterType;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeMode {
    #[default]
    Dark,
    Paper,
}

pub const ACCENT: egui::Color32 = egui::Color32::from_rgb(0, 128, 255);
pub const CANVAS_BG: egui::Color32 = egui::Color32::from_rgb(20, 22, 26);
pub const PANEL_BG: egui::Color32 = egui::Color32::from_rgb(27, 30, 36);
pub const BORDER: egui::Color32 = egui::Color32::from_rgb(42, 46, 55);

#[derive(Clone, Copy)]
pub struct Palette {
    pub paper: bool,
    pub canvas: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub grid: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    pub selected: Color32,
    pub chapter_row: Color32,
    pub hover: Color32,
    pub inset: Color32,
    pub lore_wing: Color32,
    pub gameplay_wing: Color32,
    pub reference_wing: Color32,
    pub comment_wing: Color32,
    pub comment_fold: Color32,
}

impl Palette {
    pub fn for_mode(mode: ThemeMode) -> Self {
        match mode {
            ThemeMode::Dark => Self {
                paper: false,
                canvas: CANVAS_BG,
                panel: PANEL_BG,
                card: Color32::from_rgb(28, 30, 36),
                border: BORDER,
                text: Color32::from_rgb(230, 234, 240),
                muted: Color32::from_rgb(170, 178, 192),
                grid: Color32::from_rgb(38, 41, 49),
                accent: ACCENT,
                on_accent: Color32::WHITE,
                selected: Color32::from_rgb(45, 56, 75),
                chapter_row: Color32::from_rgb(36, 42, 62),
                hover: Color32::from_rgb(35, 39, 48),
                inset: Color32::from_rgb(36, 40, 49),
                lore_wing: Color32::from_rgb(28, 30, 36),
                gameplay_wing: Color32::from_rgb(30, 35, 42),
                reference_wing: Color32::from_rgb(44, 42, 38),
                comment_wing: Color32::from_rgb(46, 45, 38),
                comment_fold: Color32::from_rgb(88, 82, 54),
            },
            ThemeMode::Paper => Self {
                paper: true,
                canvas: Color32::from_rgb(246, 242, 234),
                panel: Color32::from_rgb(250, 247, 240),
                card: Color32::from_rgb(255, 253, 247),
                border: Color32::from_rgb(202, 194, 180),
                text: Color32::from_rgb(42, 39, 34),
                muted: Color32::from_rgb(94, 87, 76),
                grid: Color32::from_rgb(226, 219, 207),
                accent: Color32::from_rgb(36, 93, 158),
                on_accent: Color32::WHITE,
                selected: Color32::from_rgb(218, 229, 241),
                chapter_row: Color32::from_rgb(232, 225, 209),
                hover: Color32::from_rgb(237, 231, 219),
                inset: Color32::from_rgb(239, 233, 221),
                lore_wing: Color32::from_rgb(251, 242, 218),
                gameplay_wing: Color32::from_rgb(229, 241, 232),
                reference_wing: Color32::from_rgb(242, 234, 221),
                comment_wing: Color32::from_rgb(252, 247, 214),
                comment_fold: Color32::from_rgb(206, 190, 140),
            },
        }
    }

    pub fn node_color(self, kind: NodeKind) -> Color32 {
        if !self.paper {
            return dark_node_color(kind);
        }
        match kind {
            NodeKind::TitlePage => Color32::from_rgb(80, 94, 108),
            NodeKind::Todo => Color32::from_rgb(126, 88, 12),
            NodeKind::Scene => Color32::from_rgb(36, 93, 158),
            NodeKind::Quest => Color32::from_rgb(25, 108, 86),
            NodeKind::Choice => Color32::from_rgb(109, 65, 155),
            NodeKind::Option => Color32::from_rgb(71, 87, 155),
            NodeKind::Lore => Color32::from_rgb(125, 83, 25),
            NodeKind::End => Color32::from_rgb(61, 65, 72),
            NodeKind::State => Color32::from_rgb(157, 65, 36),
            NodeKind::Chapter => Color32::from_rgb(68, 81, 143),
            NodeKind::Dialogue => Color32::from_rgb(35, 104, 119),
            NodeKind::Jump => Color32::from_rgb(73, 86, 109),
            NodeKind::Comment => Color32::from_rgb(126, 88, 12),
            NodeKind::Material => Color32::from_rgb(126, 88, 12),
            NodeKind::Drawing => Color32::from_rgb(126, 88, 12),
        }
    }

    pub fn header_text_color(self, kind: NodeKind) -> Color32 {
        if self.paper {
            Color32::WHITE
        } else {
            dark_header_text_color(kind)
        }
    }

    pub fn node_header_color(self, kind: NodeKind) -> Color32 {
        let base = self.node_color(kind);
        if !self.paper && self.header_text_color(kind) != Color32::WHITE {
            mix_rgb(base, Color32::WHITE, 0.12)
        } else {
            scale_rgb(base, 0.88)
        }
    }

    pub fn selected_stroke_color(self, kind: NodeKind) -> Color32 {
        let base = self.node_color(kind);
        if self.paper {
            scale_rgb(base, 0.80)
        } else {
            mix_rgb(base, Color32::WHITE, 0.22)
        }
    }
}

fn scale_rgb(color: Color32, factor: f32) -> Color32 {
    let scale = |channel: u8| (f32::from(channel) * factor).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(scale(color.r()), scale(color.g()), scale(color.b()))
}

fn mix_rgb(base: Color32, target: Color32, amount: f32) -> Color32 {
    let mix = |from: u8, to: u8| {
        let from = f32::from(from);
        let to = f32::from(to);
        (from + (to - from) * amount).round().clamp(0.0, 255.0) as u8
    };
    Color32::from_rgb(mix(base.r(), target.r()), mix(base.g(), target.g()), mix(base.b(), target.b()))
}

pub fn palette(ctx: &egui::Context) -> Palette {
    Palette::for_mode(if ctx.style().visuals.dark_mode { ThemeMode::Dark } else { ThemeMode::Paper })
}

pub fn configure_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = Palette::for_mode(mode);
    let mut visuals = if p.paper { egui::Visuals::light() } else { egui::Visuals::dark() };
    visuals.override_text_color = Some(p.text);
    visuals.panel_fill = p.panel;
    visuals.window_fill = p.panel;
    visuals.faint_bg_color = p.panel;
    visuals.extreme_bg_color = p.canvas;
    visuals.widgets.noninteractive.weak_bg_fill = p.panel;
    visuals.widgets.noninteractive.bg_fill = p.panel;
    visuals.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.inactive.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.hovered.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.widgets.active.fg_stroke = egui::Stroke::new(1.0_f32, p.text);
    visuals.selection.bg_fill = p.selected;
    visuals.selection.stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.hyperlink_color = p.accent;
    visuals.widgets.active.bg_fill = p.selected;
    visuals.widgets.active.weak_bg_fill = p.selected;
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, p.accent);
    visuals.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0_f32, p.border);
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

fn dark_node_color(kind: NodeKind) -> Color32 {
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
        NodeKind::Comment => Color32::from_rgb(214, 170, 72),
        NodeKind::Material => Color32::from_rgb(214, 170, 72),
        NodeKind::Drawing => Color32::from_rgb(214, 170, 72),
    }
}

fn dark_header_text_color(kind: NodeKind) -> Color32 {
    match kind {
        NodeKind::Scene
        | NodeKind::Choice
        | NodeKind::Option
        | NodeKind::State
        | NodeKind::Chapter
        | NodeKind::Jump
        | NodeKind::Comment
        | NodeKind::Material
        | NodeKind::Drawing => Color32::WHITE,
        NodeKind::TitlePage | NodeKind::Todo | NodeKind::Quest | NodeKind::Lore | NodeKind::Dialogue => Color32::from_rgb(18, 20, 24),
        NodeKind::End => Color32::WHITE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn luminance(color: Color32) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.04045 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    #[test]
    fn comment_fold_contrasts_with_sticky_note_body() {
        for mode in [ThemeMode::Dark, ThemeMode::Paper] {
            let palette = Palette::for_mode(mode);
            let body = luminance(palette.comment_wing);
            let fold = luminance(palette.comment_fold);
            let ratio = (body.max(fold) + 0.05) / (body.min(fold) + 0.05);
            assert!(ratio >= 1.5, "{mode:?} contrast ratio {ratio}");
        }
    }

    #[test]
    fn paper_text_and_headers_have_high_contrast() {
        let palette = Palette::for_mode(ThemeMode::Paper);
        assert!((luminance(palette.card) + 0.05) / (luminance(palette.text) + 0.05) >= 4.5);
        for kind in NodeKind::ALL {
            let light = luminance(palette.header_text_color(kind));
            let dark = luminance(palette.node_header_color(kind));
            assert!((light + 0.05) / (dark + 0.05) >= 4.5, "{kind:?}");
        }
    }

    #[test]
    fn node_header_colors_improve_title_contrast() {
        for mode in [ThemeMode::Dark, ThemeMode::Paper] {
            let palette = Palette::for_mode(mode);
            for kind in NodeKind::ALL {
                let text = luminance(palette.header_text_color(kind));
                let base = luminance(palette.node_color(kind));
                let header = luminance(palette.node_header_color(kind));
                let base_ratio = (base.max(text) + 0.05) / (base.min(text) + 0.05);
                let header_ratio = (header.max(text) + 0.05) / (header.min(text) + 0.05);
                assert!(header_ratio >= base_ratio, "{mode:?} {kind:?}: {base_ratio} -> {header_ratio}");
            }
        }
    }

    #[test]
    fn both_themes_keep_text_readable_on_surfaces() {
        for mode in [ThemeMode::Dark, ThemeMode::Paper] {
            let palette = Palette::for_mode(mode);
            for surface in [palette.panel, palette.card, palette.canvas, palette.selected] {
                for color in [palette.text, palette.muted] {
                    let bg = luminance(surface);
                    let fg = luminance(color);
                    let ratio = (bg.max(fg) + 0.05) / (bg.min(fg) + 0.05);
                    assert!(ratio >= 4.5, "{mode:?} text contrast {ratio}");
                }
            }
        }
    }

    #[test]
    fn app_theme_exposes_strong_text_using_palette_text() {
        for mode in [ThemeMode::Dark, ThemeMode::Paper] {
            let palette = Palette::for_mode(mode);
            let ctx = egui::Context::default();
            configure_theme(&ctx, mode);
            let visuals = ctx.style().visuals.clone();
            assert_eq!(visuals.text_color(), palette.text, "{mode:?}");
            assert_eq!(visuals.strong_text_color(), palette.text, "{mode:?}");
            assert_eq!(visuals.widgets.active.text_color(), palette.text, "{mode:?}");
        }
    }
}
