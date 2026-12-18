use crate::app::{IconTool, LoreCraftApp};
use crate::characters::{Character, StateVar, ICON_SIZE};
use eframe::egui;

pub fn render_panel(app: &mut LoreCraftApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        if ui.small_button(crate::i18n::t(app.lang, "characters.add")).clicked() {
            let id = app.project.add_character(Character {
                id: 0,
                name: String::new(),
                role: String::new(),
                age: String::new(),
                color: [100, 170, 220],
                vars: Vec::new(),
                icon: Some(vec![0; ICON_SIZE * ICON_SIZE]),
                icon_hidden: false,
            });
            if let Some(character) = app.project.character_mut(id) {
                character.name = format!("{} {id}", crate::i18n::t(app.lang, "characters.title")).to_uppercase();
            }
            app.selected_character = Some(id);
        }

        let mut delete_id = None;
        for character in &app.project.characters {
            ui.horizontal(|ui| {
                let row_w = (ui.available_width() - 30.0).max(20.0);
                let (row_rect, row_response) = ui.allocate_exact_size(egui::vec2(row_w, 22.0), egui::Sense::click());
                if app.selected_character == Some(character.id) {
                    ui.painter().rect_filled(row_rect, 3.0, egui::Color32::from_rgb(45, 98, 165));
                } else if row_response.hovered() {
                    ui.painter().rect_filled(row_rect, 3.0, egui::Color32::from_rgb(38, 43, 53));
                }
                let icon_rect = egui::Rect::from_min_size(row_rect.min + egui::vec2(1.0, 1.0), egui::vec2(20.0, 20.0));
                if let Some(icon) = character.icon.as_deref().filter(|icon| !character.icon_hidden && icon_has_visible_pixels(icon)) {
                    draw_icon_preview(ui, icon, icon_rect);
                } else if !character.icon_hidden {
                    ui.painter().circle_filled(
                        icon_rect.center(),
                        7.0,
                        egui::Color32::from_rgb(character.color[0], character.color[1], character.color[2]),
                    );
                }
                let name_rect = egui::Rect::from_min_max(egui::pos2(row_rect.left() + 25.0, row_rect.top()), row_rect.right_bottom());
                let name_color =
                    if app.selected_character == Some(character.id) { egui::Color32::WHITE } else { egui::Color32::from_rgb(205, 211, 222) };
                ui.painter().with_clip_rect(name_rect).text(
                    name_rect.left_center(),
                    egui::Align2::LEFT_CENTER,
                    character.name.to_uppercase(),
                    egui::FontId::proportional(12.0),
                    name_color,
                );
                if row_response.clicked() {
                    app.selected_character = Some(character.id);
                }
                if ui.add_sized([22.0, 22.0], egui::Button::new("×")).clicked() {
                    delete_id = Some(character.id);
                }
            });
        }
        if let Some(id) = delete_id {
            app.project.delete_character(id);
            if app.selected_character == Some(id) {
                app.selected_character = app.project.characters.first().map(|character| character.id);
            }
        }
    });
}

pub fn render_inspector(app: &mut LoreCraftApp, ui: &mut egui::Ui) {
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let Some(id) = app.selected_character else {
            return;
        };
        let Some(character) = app.project.character_mut(id) else {
            return;
        };
        ui.label(crate::i18n::t(app.lang, "characters.name"));
        if ui.add(egui::TextEdit::singleline(&mut character.name).desired_width(ui.available_width())).changed() {
            character.name = character.name.to_uppercase();
        }
        ui.label(crate::i18n::t(app.lang, "characters.role"));
        ui.add(egui::TextEdit::singleline(&mut character.role).desired_width(ui.available_width()));
        ui.label(crate::i18n::t(app.lang, "char.age"));
        ui.add(egui::TextEdit::singleline(&mut character.age).desired_width(ui.available_width()));
        ui.label(crate::i18n::t(app.lang, "characters.color"));
        ui.color_edit_button_srgb(&mut character.color);

        ui.separator();
        ui.label(crate::i18n::t(app.lang, "characters.vars"));
        let mut remove_var = None;
        for (index, var) in character.vars.iter_mut().enumerate() {
            let row_w = ui.available_width().max(120.0);
            ui.allocate_ui_with_layout(egui::vec2(row_w, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.set_max_width(row_w);
                ui.spacing_mut().item_spacing.x = 4.0;
                let field_w = ((row_w - 30.0) * 0.5).max(32.0);
                ui.add(egui::TextEdit::singleline(&mut var.key).desired_width(field_w));
                ui.add(egui::TextEdit::singleline(&mut var.value).desired_width(field_w));
                if ui.add_sized([22.0, 22.0], egui::Button::new("×")).clicked() {
                    remove_var = Some(index);
                }
            });
        }
        if let Some(index) = remove_var {
            character.vars.remove(index);
        }
        if ui.small_button(crate::i18n::t(app.lang, "characters.add_var")).clicked() {
            character.vars.push(StateVar { key: String::new(), value: String::new() });
        }

        ui.separator();
        if character.icon.as_ref().is_some_and(|icon| icon.len() != ICON_SIZE * ICON_SIZE) {
            character.icon = Some(vec![0; ICON_SIZE * ICON_SIZE]);
        }
        let mut toggle_icon_hidden = false;
        let mut clear_icon = false;
        ui.horizontal_wrapped(|ui| {
            if ui.selectable_label(app.icon_tool == IconTool::Brush, crate::i18n::t(app.lang, "char.brush")).clicked() {
                app.icon_tool = IconTool::Brush;
            }
            if ui.selectable_label(app.icon_tool == IconTool::Fill, crate::i18n::t(app.lang, "char.fill")).clicked() {
                app.icon_tool = IconTool::Fill;
            }
            if ui.selectable_label(app.icon_tool == IconTool::Eraser, crate::i18n::t(app.lang, "characters.eraser")).clicked() {
                app.icon_tool = IconTool::Eraser;
            }
            clear_icon = ui.small_button(crate::i18n::t(app.lang, "characters.clear")).clicked();
            toggle_icon_hidden = ui.selectable_label(character.icon_hidden, crate::i18n::t(app.lang, "characters.no_icon")).clicked();
        });
        if toggle_icon_hidden {
            character.icon_hidden = !character.icon_hidden;
        }
        if clear_icon {
            if let Some(icon) = character.icon.as_mut() {
                icon.fill(0);
            }
        }
        if character.icon.is_none() && ui.small_button(crate::i18n::t(app.lang, "characters.make_icon")).clicked() {
            character.icon = Some(vec![0; ICON_SIZE * ICON_SIZE]);
        }

        if character.icon.is_some() && !character.icon_hidden {
            let cell = ((ui.available_width() - 8.0) / ICON_SIZE as f32).floor().clamp(6.0, 12.0);
            let side = cell * ICON_SIZE as f32;
            let (rect, response) = ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::click_and_drag());
            let (pointer, primary_down, primary_clicked, secondary_down) = ui.input(|input| {
                (
                    input.pointer.interact_pos(),
                    input.pointer.button_down(egui::PointerButton::Primary),
                    input.pointer.button_clicked(egui::PointerButton::Primary),
                    input.pointer.button_down(egui::PointerButton::Secondary),
                )
            });
            if let Some(pointer) = pointer.filter(|pointer| response.hovered() && rect.contains(*pointer)) {
                let x = ((pointer.x - rect.left()) / cell) as usize;
                let y = ((pointer.y - rect.top()) / cell) as usize;
                let index = y * ICON_SIZE + x;
                if let Some(icon) = character.icon.as_mut() {
                    let brush_color = u32::from_be_bytes([255, character.color[0], character.color[1], character.color[2]]);
                    if secondary_down {
                        if let Some(pixel) = icon.get_mut(index) {
                            *pixel = 0;
                        }
                    } else if primary_clicked {
                        match app.icon_tool {
                            IconTool::Brush => {
                                if let Some(pixel) = icon.get_mut(index) {
                                    *pixel = brush_color;
                                }
                            }
                            IconTool::Eraser => {
                                if let Some(pixel) = icon.get_mut(index) {
                                    *pixel = 0;
                                }
                            }
                            IconTool::Fill => crate::characters::flood_fill_icon(icon, x, y, brush_color),
                        }
                    } else if primary_down && app.icon_tool != IconTool::Fill {
                        if let Some(pixel) = icon.get_mut(index) {
                            *pixel = if app.icon_tool == IconTool::Eraser { 0 } else { brush_color };
                        }
                    }
                }
            }
            if let Some(icon) = character.icon.as_ref() {
                draw_icon_editor(ui, icon, rect, cell);
            }
        }
    });
}

fn icon_pixel_color(value: u32) -> Option<egui::Color32> {
    if value == 0 {
        return None;
    }
    let alpha = (value >> 24) as u8;
    let alpha = if alpha == 0 { 255 } else { alpha };
    Some(egui::Color32::from_rgba_unmultiplied((value >> 16) as u8, (value >> 8) as u8, value as u8, alpha))
}

pub fn icon_has_visible_pixels(icon: &[u32]) -> bool {
    icon.len() == ICON_SIZE * ICON_SIZE && icon.iter().any(|value| icon_pixel_color(*value).is_some())
}

pub fn draw_icon_preview(ui: &egui::Ui, icon: &[u32], rect: egui::Rect) {
    if icon.len() != ICON_SIZE * ICON_SIZE || rect.width() <= 0.0 || rect.height() <= 0.0 {
        return;
    }
    let painter = ui.painter().with_clip_rect(rect);
    let cell_w = rect.width() / ICON_SIZE as f32;
    let cell_h = rect.height() / ICON_SIZE as f32;
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let Some(color) = icon_pixel_color(icon[y * ICON_SIZE + x]) else {
                continue;
            };
            let pixel_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + x as f32 * cell_w, rect.top() + y as f32 * cell_h),
                egui::pos2(rect.left() + (x + 1) as f32 * cell_w + 0.25, rect.top() + (y + 1) as f32 * cell_h + 0.25),
            );
            painter.rect_filled(pixel_rect, 0.0, color);
        }
    }
}

fn draw_icon_editor(ui: &egui::Ui, icon: &[u32], rect: egui::Rect, cell: f32) {
    if icon.len() != ICON_SIZE * ICON_SIZE {
        return;
    }
    let painter = ui.painter();
    for y in 0..ICON_SIZE {
        for x in 0..ICON_SIZE {
            let value = icon[y * ICON_SIZE + x];
            let color = icon_pixel_color(value).unwrap_or(egui::Color32::from_gray(40));
            let pixel_rect = egui::Rect::from_min_max(
                egui::pos2(rect.left() + x as f32 * cell, rect.top() + y as f32 * cell),
                egui::pos2(rect.left() + (x + 1) as f32 * cell, rect.top() + (y + 1) as f32 * cell),
            );
            painter.rect_filled(pixel_rect, 0.0, color);
            painter.rect_stroke(pixel_rect, 0.0, egui::Stroke::new(0.5_f32, egui::Color32::from_gray(52)), egui::StrokeKind::Inside);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_preview_detects_argb_and_legacy_rgb_pixels() {
        let mut icon = vec![0; ICON_SIZE * ICON_SIZE];
        assert!(!icon_has_visible_pixels(&icon));
        icon[0] = 0x00FF8040;
        assert!(icon_has_visible_pixels(&icon));
        icon[0] = 0xFF112233;
        assert!(icon_has_visible_pixels(&icon));
        assert!(icon_pixel_color(0).is_none());
    }
}
