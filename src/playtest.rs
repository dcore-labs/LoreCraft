use crate::graph::LoreCraftProject;
use crate::i18n::{t, Lang};
use eframe::egui;
use std::collections::HashMap;

#[derive(Default)]
pub struct PlaytestState {
    pub open: bool,
    pub start_id: Option<u64>,
    pub current_id: Option<u64>,
    pub history: Vec<u64>,
    pub runtime_vars: HashMap<u64, Vec<crate::characters::StateVar>>,
}

impl PlaytestState {
    pub fn start(&mut self, start_id: u64) {
        self.open = true;
        self.start_id = Some(start_id);
        self.current_id = Some(start_id);
        self.history.clear();
        self.runtime_vars.clear();
    }
}

pub fn show(ctx: &egui::Context, project: &LoreCraftProject, state: &mut PlaytestState, lang: Lang) -> Option<u64> {
    if !state.open {
        return None;
    }
    state.runtime_vars = project.characters.iter().map(|character| (character.id, character.vars.clone())).collect();
    for id in state.history.iter().chain(state.current_id.iter()) {
        if let Some(node) = project.node(*id) { crate::characters::apply_state_changes(&mut state.runtime_vars, &node.state_changes); }
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return None;
    }

    let mut open = state.open;
    let mut jump_to: Option<u64> = None;

    egui::Window::new(t(lang, "playtest.title"))
        .id(egui::Id::new("playtest_window"))
        .order(egui::Order::Foreground)
        .open(&mut open)
        .default_size([640.0, 500.0])
        .collapsible(false)
        .show(ctx, |ui| {
            let node = state.current_id.and_then(|id| project.node(id));
            match &node {
                Some(n) => {
                    ui.label(format!("{}: {}", t(lang, "playtest.step"), state.history.len() + 1));

                    ui.horizontal(|ui| {
                        if ui.add_enabled(!state.history.is_empty(), egui::Button::new(t(lang, "playtest.back"))).clicked() {
                            if let Some(prev_id) = state.history.pop() {
                                state.current_id = Some(prev_id);
                            }
                        }
                        if ui.button(t(lang, "playtest.restart")).clicked() {
                            state.current_id = state.start_id;
                            state.history.clear();
                        }
                        if ui.button(t(lang, "playtest.open_editor")).clicked() {
                            jump_to = Some(n.id);
                        }
                    });

                    ui.separator();

                    egui::CollapsingHeader::new(t(lang, "state.title")).default_open(false).show(ui, |ui| {
                        for character in &project.characters {
                            ui.horizontal(|ui| {
                                if !character.icon_hidden { if let Some(icon) = &character.icon { draw_icon(ui, icon); } }
                                ui.colored_label(egui::Color32::from_rgb(character.color[0], character.color[1], character.color[2]), character.name.to_uppercase());
                                if let Some(vars) = state.runtime_vars.get(&character.id) { for var in vars { ui.label(format!("{}: {}", var.key, var.value)); } }
                            });
                        }
                    });

                    egui::ScrollArea::vertical().auto_shrink([false, false]).max_height(240.0).show(ui, |ui| {
                        ui.colored_label(n.kind.clone().color(), "●");
                        ui.heading(&n.title);
                        if matches!(n.kind, crate::graph::NodeKind::Scene | crate::graph::NodeKind::Quest | crate::graph::NodeKind::Dialogue)
                            && !n.location.trim().is_empty()
                        {
                            ui.label(egui::RichText::new(&n.location).small().weak());
                        }
                        if n.kind == crate::graph::NodeKind::TitlePage {
                            if let Some(meta) = &n.title_page {
                                for (label, value) in [
                                    ("title_page.title", &meta.title),
                                    ("title_page.author", &meta.author),
                                    ("title_page.draft_date", &meta.draft_date),
                                    ("title_page.contact", &meta.contact),
                                    ("title_page.logline", &meta.logline),
                                ] {
                                    if !value.trim().is_empty() {
                                        ui.label(format!("{}: {}", t(lang, label), value));
                                    }
                                }
                            }
                        } else {
                            ui.add(egui::Label::new(&n.content).wrap());
                        }
                    });

                    ui.separator();

                    ui.horizontal_wrapped(|ui| {
                        let mut outputs: Vec<_> = n
                            .outputs
                            .iter()
                            .filter_map(|output| {
                                let target = project.node(output.target?)?;
                                Some((output, target))
                            })
                            .collect();
                        outputs.sort_by_key(|(_, target)| !target.kind.is_spine());
                        for (output, target) in outputs {
                            if let Some(tid) = output.target {
                                let button = egui::Button::new(egui::RichText::new(&target.title).color(target.kind.header_text_color()))
                                    .fill(target.kind.color());
                                if ui.add(button).clicked() {
                                    state.history.push(n.id);
                                    state.current_id = Some(tid);
                                }
                            }
                        }
                    });

                    if n.kind == crate::graph::NodeKind::End || n.outputs.iter().all(|o| o.target.is_none()) {
                        ui.weak(t(lang, "playtest.end"));
                    }
                }
                None => {
                    ui.label(t(lang, "playtest.missing"));
                }
            }
        });

    if jump_to.is_some() {
        open = false;
    }

    state.open = open;
    jump_to
}

fn draw_icon(ui: &mut egui::Ui, icon: &[u32]) {
    if icon.len() != crate::characters::ICON_SIZE * crate::characters::ICON_SIZE { return; }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    for y in 0..crate::characters::ICON_SIZE { for x in 0..crate::characters::ICON_SIZE { let value = icon[y * crate::characters::ICON_SIZE + x]; let color = egui::Color32::from_rgba_unmultiplied((value >> 16) as u8, (value >> 8) as u8, value as u8, (value >> 24) as u8); ui.painter().rect_filled(egui::Rect::from_min_size(rect.min + egui::vec2(x as f32, y as f32), egui::vec2(1.0, 1.0)), 0.0, color); } }
}
