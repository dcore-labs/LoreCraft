use crate::graph::LoreCraftProject;
use crate::i18n::{t, Lang};
use crate::theme;
use eframe::egui;
use lorecraft_core::script::{classify_line, cycle_element_on_tab, estimate_page_count, next_element_on_enter, ScriptElement, ScriptValidationError};

const ALL_ELEMENTS: [ScriptElement; 6] = [
    ScriptElement::SceneHeading,
    ScriptElement::Action,
    ScriptElement::Character,
    ScriptElement::Parenthetical,
    ScriptElement::Dialogue,
    ScriptElement::Transition,
];

fn element_key(element: ScriptElement) -> &'static str {
    match element {
        ScriptElement::SceneHeading => "script.element.scene_heading",
        ScriptElement::Action => "script.element.action",
        ScriptElement::Character => "script.element.character",
        ScriptElement::Parenthetical => "script.element.parenthetical",
        ScriptElement::Dialogue => "script.element.dialogue",
        ScriptElement::Transition => "script.element.transition",
    }
}

fn element_label(element: ScriptElement, lang: Lang) -> String {
    t(lang, element_key(element)).to_string()
}

fn classify_elements(lines: &[String]) -> Vec<ScriptElement> {
    let mut elements = Vec::with_capacity(lines.len());
    let mut prev = None;
    for line in lines {
        let element = classify_line(line, prev);
        elements.push(element);
        prev = Some(element);
    }
    elements
}

/// Returns `(left_fraction, width_fraction)` relative to the sheet width.
fn element_margins(element: ScriptElement) -> (f32, f32) {
    match element {
        ScriptElement::SceneHeading => (0.18, 0.71),
        ScriptElement::Action => (0.18, 0.71),
        ScriptElement::Character => (0.44, 0.44),
        ScriptElement::Parenthetical => (0.36, 0.32),
        ScriptElement::Dialogue => (0.29, 0.44),
        ScriptElement::Transition => (0.55, 0.33),
    }
}

fn is_uppercase_style(element: ScriptElement) -> bool {
    matches!(element, ScriptElement::SceneHeading | ScriptElement::Character | ScriptElement::Transition)
}

/// Renders the Final Draft-style Script mode.
/// Returns `true` if the script text was edited this frame.
pub fn show(ui: &mut egui::Ui, project: &mut LoreCraftProject, lang: Lang, error: &mut Option<ScriptValidationError>) -> bool {
    let palette = theme::palette(ui.ctx());
    let dark_paper_id = egui::Id::new("script_ui_dark_paper");
    let mut dark_paper = ui.ctx().data(|data| data.get_temp::<bool>(dark_paper_id)).unwrap_or(false);

    let desk_color = if dark_paper {
        egui::Color32::from_rgb(12, 13, 16)
    } else if palette.paper {
        egui::Color32::from_rgb(228, 226, 222)
    } else {
        egui::Color32::from_rgb(18, 20, 24)
    };
    ui.painter().rect_filled(ui.max_rect(), 0.0, desk_color);

    let paper_fill = if dark_paper {
        egui::Color32::from_rgb(36, 38, 43)
    } else if palette.paper {
        egui::Color32::from_rgb(255, 251, 242)
    } else {
        egui::Color32::from_rgb(246, 244, 238)
    };
    let ink = if dark_paper { egui::Color32::from_rgb(236, 234, 228) } else { egui::Color32::from_rgb(28, 26, 24) };
    let sheet_border = if dark_paper {
        egui::Color32::from_rgb(78, 82, 90)
    } else if palette.paper {
        egui::Color32::from_rgb(196, 188, 174)
    } else {
        egui::Color32::from_rgb(120, 118, 112)
    };

    let mut lines: Vec<String> = project.script_text.as_deref().unwrap_or("").split('\n').map(|line| line.to_string()).collect();
    if lines.is_empty() {
        lines.push(String::new());
    }

    let elements_id = egui::Id::new("script_ui_elements");
    let active_line_id = egui::Id::new("script_ui_active_line");
    let pending_focus_id = egui::Id::new("script_ui_pending_focus");
    let mut elements = ui.ctx().data(|data| data.get_temp::<Vec<ScriptElement>>(elements_id)).unwrap_or_default();
    if elements.len() != lines.len() {
        elements = classify_elements(&lines);
    }
    let max_line = lines.len().saturating_sub(1);
    let mut active_line = ui.ctx().data(|data| data.get_temp::<usize>(active_line_id)).unwrap_or(0).min(max_line);
    let mut pending_focus: Option<usize> = ui
        .ctx()
        .data(|data| data.get_temp::<Option<usize>>(pending_focus_id))
        .unwrap_or(None)
        .filter(|&index| index <= max_line);
    let mut changed = false;
    let mut enter_consumed = false;
    let mut scroll_target: Option<usize> = None;
    let last_error_line_id = egui::Id::new("script_ui_last_error_line");
    let prev_error_line: Option<usize> = ui.ctx().data(|data| data.get_temp::<Option<usize>>(last_error_line_id)).unwrap_or(None);
    let mut error_line: Option<usize> = error.as_ref().map(|err| err.line.saturating_sub(1).min(max_line));

    // When a new validation error appears, jump straight to the offending line and focus it.
    if let Some(index) = error_line {
        if prev_error_line != Some(index) {
            pending_focus = Some(index);
            active_line = index;
            scroll_target = Some(index);
        }
    }

    // Keyboard interception must happen BEFORE TextEdits are rendered so multiline TextEdit
    // never consumes Enter to insert an in-line newline, and egui never handles Tab focus
    // navigation (which would jump to the next widget or the menu bar).
    let focused_line_id = egui::Id::new(("script_line", active_line));
    let line_has_focus = ui.ctx().memory(|memory| memory.has_focus(focused_line_id));
    if line_has_focus {
        let tab = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Tab));
        let enter = ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));
        let backspace = active_line > 0
            && lines[active_line].is_empty()
            && ui.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Backspace));
        if enter {
            let next_element = next_element_on_enter(elements[active_line]);
            lines.insert(active_line + 1, String::new());
            elements.insert(active_line + 1, next_element);
            active_line += 1;
            pending_focus = Some(active_line);
            enter_consumed = true;
            changed = true;
        } else if tab {
            // Keep active_line strictly locked so egui cannot move focus down to the next line.
            elements[active_line] = cycle_element_on_tab(elements[active_line]);
            pending_focus = Some(active_line);
        } else if backspace {
            lines.remove(active_line);
            elements.remove(active_line);
            active_line -= 1;
            pending_focus = Some(active_line);
            changed = true;
        }
    }

    // Validation error banner (persisted across frames; dismissible and auto-cleared on valid text).
    if let Some(err) = error.as_ref() {
        let banner_text = t(lang, "script.error.line").replace("{line}", &err.line.to_string()).replace("{message}", &err.message);
        let mut dismissed = false;
        let mut banner_clicked = false;
        let _banner = egui::Frame::new().fill(egui::Color32::from_rgb(160, 35, 35)).inner_margin(egui::Margin::symmetric(12, 6)).show(ui, |ui| {
            ui.horizontal(|ui| {
                banner_clicked = ui.add(egui::Label::new(egui::RichText::new(banner_text).color(egui::Color32::WHITE).strong()).sense(egui::Sense::click())).clicked();
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let close = egui::Button::new(egui::RichText::new("×").color(egui::Color32::WHITE).strong()).frame(false);
                    if ui.add(close).clicked() {
                        dismissed = true;
                    }
                });
            });
        });
        ui.add_space(4.0);
        if dismissed {
            *error = None;
            error_line = None;
            pending_focus = Some(active_line);
        } else if banner_clicked {
            if let Some(index) = error_line {
                pending_focus = Some(index);
                active_line = index;
                scroll_target = Some(index);
            }
        }
    }

    // Compact bar: active element label, element buttons, page counter.
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let active_label = t(lang, "script.bar.element").replace("{element}", &element_label(elements[active_line], lang));
        ui.label(egui::RichText::new(active_label).small().color(palette.text));
        ui.separator();
        for element in ALL_ELEMENTS {
            let is_active = elements[active_line] == element;
            let button = if is_active {
                egui::Button::new(egui::RichText::new(element_label(element, lang)).strong().color(palette.on_accent))
                    .fill(palette.accent)
                    .stroke(egui::Stroke::new(1.5_f32, palette.accent))
            } else {
                egui::Button::new(egui::RichText::new(element_label(element, lang)).color(palette.text))
                    .fill(palette.card)
                    .stroke(egui::Stroke::new(1.0_f32, palette.border))
            };
            if ui.add(button).clicked() {
                elements[active_line] = element;
                pending_focus = Some(active_line);
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let total_pages = estimate_page_count(project.script_text.as_deref().unwrap_or("")).max(1);
            let current_page = (active_line / 55 + 1).clamp(1, total_pages);
            let page_text = t(lang, "script.pages").replace("{current}", &current_page.to_string()).replace("{total}", &total_pages.to_string());
            ui.label(egui::RichText::new(page_text).small().color(palette.muted));
            ui.add_space(8.0);
            // Compact light/dark paper toggle button on the Script toolbar
            let paper_toggle_label = t(lang, if dark_paper { "script.paper.light" } else { "script.paper.dark" });
            if ui.button(paper_toggle_label).clicked() {
                dark_paper = !dark_paper;
                ui.ctx().data_mut(|data| data.insert_temp(dark_paper_id, dark_paper));
            }
            ui.add_space(8.0);
        });
    });
    ui.add_space(4.0);

    // Disable accidental click-drag panning of the paper sheet; only allow vertical scrolling
    let scroll_area = egui::ScrollArea::vertical().id_salt("script_ui_scroll").drag_to_scroll(false).auto_shrink([false, false]);

    ui.vertical_centered(|ui| {
        scroll_area.show(ui, |ui| {
            ui.vertical_centered(|ui| {
                let sheet_width = (ui.available_width() - 32.0).clamp(320.0, 816.0);
                egui::Frame::new()
                    .fill(paper_fill)
                    .stroke(egui::Stroke::new(1.0_f32, sheet_border))
                    .inner_margin(egui::Margin::symmetric(24, 24))
                    .shadow(egui::epaint::Shadow { offset: [0, 6], blur: 18, spread: 0, color: egui::Color32::from_black_alpha(70) })
                    .show(ui, |ui| {
                        ui.set_width(sheet_width);
                        ui.set_min_height(1056.0);
                        // Lines must stack tightly; vertical rhythm is driven only by explicit add_space calls below.
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let full_width = ui.available_width();
                        let muted_page_num = if dark_paper {
                            egui::Color32::from_rgb(150, 154, 162)
                        } else if palette.paper {
                            egui::Color32::from_rgb(120, 112, 100)
                        } else {
                            egui::Color32::from_rgb(150, 148, 142)
                        };
                        let line_is_empty: Vec<bool> = lines.iter().map(|line| line.trim().is_empty()).collect();
                        for (index, line) in lines.iter_mut().enumerate() {
                            // Visual US Letter page break every 55 lines, matching estimate_page_count.
                            if index > 0 && index % 55 == 0 {
                                let page_number = index / 55 + 1;
                                let band_height = 20.0;
                                let (band_rect, _) = ui.allocate_exact_size(egui::vec2(full_width, band_height), egui::Sense::hover());
                                ui.painter().rect_filled(band_rect, 0.0, desk_color);
                                ui.painter().line_segment(
                                    [band_rect.left_top(), band_rect.right_top()],
                                    egui::Stroke::new(1.0_f32, sheet_border.gamma_multiply(0.5)),
                                );
                                ui.painter().line_segment(
                                    [band_rect.left_bottom(), band_rect.right_bottom()],
                                    egui::Stroke::new(1.0_f32, sheet_border.gamma_multiply(0.5)),
                                );
                                // Tiny right-aligned page number at the top of the next page.
                                ui.allocate_ui_with_layout(
                                    egui::vec2(full_width, 16.0),
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        ui.add_space(4.0);
                                        ui.label(egui::RichText::new(format!("{page_number}.")).small().color(muted_page_num));
                                    },
                                );
                            }

                            let element = elements[index];
                            let current_empty = line_is_empty[index];
                            let prev_empty = index == 0 || line_is_empty[index - 1];
                            let prev_element = if index > 0 { Some(elements[index - 1]) } else { None };
                            // Final Draft-style vertical spacing between lines.
                            let gap = if current_empty {
                                4.0
                            } else if index == 0 || prev_empty {
                                4.0
                            } else if matches!(element, ScriptElement::SceneHeading | ScriptElement::Character) {
                                14.0
                            } else if matches!(element, ScriptElement::Parenthetical | ScriptElement::Dialogue)
                                && matches!(prev_element, Some(ScriptElement::Character))
                            {
                                1.0
                            } else if element == ScriptElement::Action
                                && matches!(prev_element, Some(ScriptElement::Action | ScriptElement::Dialogue))
                            {
                                9.0
                            } else {
                                0.0
                            };
                            if gap > 0.0 {
                                ui.add_space(gap);
                            }
                            let row_left = ui.cursor().left();
                            let is_error_line = error_line == Some(index);

                            let (left_fraction, width_fraction) = element_margins(element);
                            let left_px = full_width * left_fraction;
                            let width_px = (full_width * width_fraction).max(80.0);
                            // Position edit with precise left margin using a horizontal row (never vertical add_space).
                            // SceneHeading: left 18%, width 71% | Action: left 18%, width 71%
                            // Character: left 44%, width 44% | Parenthetical: left 36%, width 32%
                            // Dialogue: left 29%, width 44% | Transition: left 55%, width 33%
                            let edit_id = egui::Id::new(("script_line", index));
                            let uppercase = is_uppercase_style(element);
                            // Use wrapping TextEdit::multiline (desired_rows(1), frame(false), fixed desired_width matching element column width)
                            // so NO line ever gets clipped or extends past the right edge of the paper sheet.
                            let mut edit = egui::TextEdit::multiline(line)
                                .id(edit_id)
                                .frame(false)
                                .font(egui::FontId::monospace(if uppercase { 13.5 } else { 13.0 }))
                                .text_color(ink)
                                .desired_width(width_px)
                                .desired_rows(1)
                                .margin(egui::Margin::ZERO);
                            if index == active_line && line_has_focus {
                                edit = edit.lock_focus(true);
                            }
                            if element == ScriptElement::Transition {
                                edit = edit.horizontal_align(egui::Align::RIGHT);
                            }
                            let row = ui.horizontal(|ui| {
                                ui.spacing_mut().item_spacing.y = 0.0;
                                if left_px > 0.0 {
                                    ui.add_space(left_px);
                                }
                                let response = ui.add(edit);
                                if pending_focus == Some(index) {
                                    response.request_focus();
                                    pending_focus = None;
                                    active_line = index;
                                }
                                if response.has_focus() {
                                    active_line = index;
                                }
                                if scroll_target == Some(index) {
                                    response.scroll_to_me(Some(egui::Align::Center));
                                }
                                if response.changed() {
                                    changed = true;
                                }
                                response
                            });
                            if is_error_line {
                                let row_rect = egui::Rect::from_min_max(
                                    egui::pos2(row_left, row.response.rect.top()),
                                    egui::pos2(row_left + full_width, row.response.rect.bottom()),
                                );
                                ui.painter().rect_filled(row_rect, 0.0, egui::Color32::from_rgba_unmultiplied(200, 45, 45, 28));
                                let accent = egui::Rect::from_min_size(row_rect.left_top(), egui::vec2(3.0, row_rect.height()));
                                ui.painter().rect_filled(accent, 0.0, egui::Color32::from_rgb(200, 45, 45));
                            }
                        }
                    });
            });
        });
    });

    if enter_consumed {
        for line in &mut lines {
            if line.contains('\n') {
                *line = line.replace('\n', "");
            }
        }
    }

    ui.ctx().data_mut(|data| {
        data.insert_temp(elements_id, elements);
        data.insert_temp(active_line_id, active_line);
        data.insert_temp(pending_focus_id, pending_focus);
        data.insert_temp(dark_paper_id, dark_paper);
        data.insert_temp(last_error_line_id, error_line);
    });

    if changed {
        project.script_text = Some(lines.join("\n"));
    }
    changed
}
