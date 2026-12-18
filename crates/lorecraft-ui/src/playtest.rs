use crate::graph::{GraphNode, LoreCraftProject, NodeKind};
use crate::i18n::{t, Lang};
use eframe::egui;
use std::collections::{HashMap, HashSet};

fn navigation_targets<'a>(project: &'a LoreCraftProject, node: &GraphNode) -> Vec<(&'a GraphNode, u64)> {
    if node.kind == NodeKind::Option {
        if let Some(target) = node.redirect_target.and_then(|id| project.node(id)).filter(|target| target.kind.is_spine()) {
            return vec![(target, target.id)];
        }
    }
    let mut targets: Vec<_> = node
        .outputs
        .iter()
        .filter_map(|output| {
            let target = project.node(output.target?)?;
            Some((target, target.id))
        })
        .collect();
    targets.sort_by_key(|(target, _)| !target.kind.is_spine());
    targets
}

pub fn story_start(project: &LoreCraftProject) -> Option<u64> {
    project
        .nodes
        .iter()
        .find(|node| node.kind == NodeKind::TitlePage)
        .or_else(|| {
            let incoming: HashSet<_> =
                project.nodes.iter().flat_map(|node| node.outputs.iter().filter_map(|port| port.target).chain(node.redirect_target)).collect();
            project.nodes.iter().find(|node| matches!(node.kind, NodeKind::Chapter | NodeKind::Scene) && !incoming.contains(&node.id))
        })
        .map(|node| node.id)
}

#[derive(Default)]
pub struct PlaytestState {
    pub open: bool,
    pub start_id: Option<u64>,
    pub current_id: Option<u64>,
    pub history: Vec<u64>,
    pub runtime_vars: HashMap<u64, Vec<crate::characters::StateVar>>,
    pub expanded_characters: HashSet<u64>,
    pub started_at: Option<std::time::Instant>,
}

impl PlaytestState {
    pub fn start(&mut self, start_id: u64) {
        self.open = true;
        self.start_id = Some(start_id);
        self.current_id = Some(start_id);
        self.history.clear();
        self.runtime_vars.clear();
        self.started_at = Some(std::time::Instant::now());
    }
}

pub fn show(ctx: &egui::Context, project: &LoreCraftProject, state: &mut PlaytestState, lang: Lang) -> Option<u64> {
    if !state.open {
        return None;
    }
    state.runtime_vars = project.characters.iter().map(|character| (character.id, character.vars.clone())).collect();
    for id in state.history.iter().chain(state.current_id.iter()) {
        if let Some(node) = project.node(*id) {
            crate::characters::apply_state_changes(&mut state.runtime_vars, &node.state_changes);
        }
    }
    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.open = false;
        return None;
    }

    let mut open = state.open;
    let mut jump_to = None;
    egui::Window::new(t(lang, "playtest.title"))
        .id(egui::Id::new("playtest_window"))
        .order(egui::Order::Foreground)
        .open(&mut open)
        .fixed_size(egui::vec2(760.0, 540.0))
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .collapsible(false)
        .show(ctx, |ui| {
            let node = state.current_id.and_then(|id| project.node(id));
            ui.horizontal(|ui| {
                if ui.add_enabled(!state.history.is_empty(), egui::Button::new(t(lang, "playtest.back"))).clicked() {
                    if let Some(prev_id) = state.history.pop() {
                        state.current_id = Some(prev_id);
                    }
                }
                if ui.button(t(lang, "playtest.restart")).clicked() {
                    state.current_id = state.start_id;
                    state.history.clear();
                    state.started_at = Some(std::time::Instant::now());
                }
                if let Some(n) = node {
                    if ui.button(t(lang, "playtest.open_editor")).clicked() {
                        jump_to = Some(n.id);
                    }
                }
                let elapsed = state.started_at.map(|started| started.elapsed()).unwrap_or_default();
                let timer = format!("⏱ {:02}:{:02}", elapsed.as_secs() / 60, elapsed.as_secs() % 60);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let step = ui.label(format!("{} {}", t(lang, "playtest.step"), state.history.len() + 1));
                    let clock = ui.label(egui::RichText::new("⏱").weak());
                    if step.hovered() || clock.hovered() || ui.rect_contains_pointer(ui.min_rect()) {
                        ui.label(egui::RichText::new(timer).weak());
                    }
                });
            });
            ui.separator();

            let mut next_target = None;
            let mut targets = Vec::new();
            let body_height = (ui.available_height() - 48.0).max(200.0);
            ui.horizontal(|ui| {
                let stage_width = (ui.available_width() - 204.0).max(260.0);
                ui.allocate_ui_with_layout(egui::vec2(stage_width, body_height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    egui::ScrollArea::vertical().id_salt("playtest_story_scroll").auto_shrink([false, false]).show(ui, |ui| {
                        if let Some(n) = node {
                            ui.horizontal(|ui| {
                                ui.colored_label(crate::theme::node_color(n.kind), "●");
                                ui.heading(&n.title);
                            });
                            if !n.location.trim().is_empty() {
                                ui.label(format!("{}: {}", t(lang, "location.label"), n.location));
                            }
                            if n.kind == NodeKind::TitlePage {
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
                            } else if n.kind == NodeKind::State {
                                if n.state_changes.is_empty() {
                                    ui.weak(t(lang, "state.title"));
                                } else {
                                    for change in &n.state_changes {
                                        ui.label(format!("{}: {}", change.key, change.value));
                                    }
                                }
                            } else {
                                ui.add(egui::Label::new(&n.content).wrap());
                            }
                            targets = navigation_targets(project, n);
                            if let Some((_, target_id)) = targets.first() {
                                next_target = Some(*target_id);
                            }
                        } else {
                            ui.label(t(lang, "playtest.missing"));
                        }
                    });
                });
                ui.separator();
                ui.allocate_ui_with_layout(egui::vec2(190.0, body_height), egui::Layout::top_down(egui::Align::Min), |ui| {
                    ui.heading(t(lang, "characters.title"));
                    egui::ScrollArea::vertical().id_salt("playtest_chars_scroll").auto_shrink([false, false]).show(ui, |ui| {
                        for character in &project.characters {
                            let expanded = state.expanded_characters.contains(&character.id);
                            let row = ui.horizontal(|ui| {
                                if !character.icon_hidden {
                                    if let Some(icon) = &character.icon {
                                        draw_character_icon(ui, icon);
                                    }
                                }
                                ui.colored_label(
                                    egui::Color32::from_rgb(character.color[0], character.color[1], character.color[2]),
                                    egui::RichText::new(character.name.to_uppercase()).strong(),
                                );
                                ui.label(if expanded { "▾" } else { "▸" });
                            });
                            let response =
                                ui.interact(row.response.rect, ui.make_persistent_id(("playtest_character", character.id)), egui::Sense::click());
                            if response.clicked() {
                                if expanded {
                                    state.expanded_characters.remove(&character.id);
                                } else {
                                    state.expanded_characters.insert(character.id);
                                }
                            }
                            if expanded {
                                if let Some(vars) = state.runtime_vars.get(&character.id) {
                                    for var in vars {
                                        ui.label(format!("{}: {}", var.key, var.value));
                                    }
                                }
                            }
                            ui.add_space(6.0);
                        }
                    });
                });
            });

            ui.separator();
            let bar_w = ui.available_width();
            let next_w = 96.0;
            let terminal = node.is_some_and(|n| n.kind == NodeKind::End) || targets.is_empty();
            ui.allocate_ui_with_layout(egui::vec2(bar_w, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                let choices_w = (bar_w - next_w - 8.0).max(120.0);
                ui.allocate_ui_with_layout(egui::vec2(choices_w, 30.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    if terminal {
                        ui.weak(t(lang, "playtest.end"));
                    } else if !targets.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            for (target, target_id) in &targets {
                                let button =
                                    egui::Button::new(egui::RichText::new(&target.title).color(crate::theme::header_text_color(target.kind)))
                                        .fill(crate::theme::node_color(target.kind));
                                if ui.add(button).clicked() {
                                    if let Some(current_id) = state.current_id {
                                        state.history.push(current_id);
                                    }
                                    state.current_id = Some(*target_id);
                                }
                            }
                        });
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if !terminal {
                        if let Some(target_id) = next_target {
                            if ui.add_sized([next_w, 26.0], egui::Button::new(t(lang, "playtest.next"))).clicked() {
                                if let Some(current_id) = state.current_id {
                                    state.history.push(current_id);
                                }
                                state.current_id = Some(target_id);
                            }
                        }
                    }
                });
            });
        });

    if jump_to.is_some() {
        open = false;
    }
    state.open = open;
    jump_to
}

fn draw_character_icon(ui: &mut egui::Ui, icon: &[u32]) {
    if icon.len() != crate::characters::ICON_SIZE * crate::characters::ICON_SIZE {
        return;
    }
    let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 16.0), egui::Sense::hover());
    crate::characters_ui::draw_icon_preview(ui, icon, rect);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn story_start_ignores_dangling_todo() {
        let mut project = LoreCraftProject::new_empty("test");
        let title = project.nodes[0].id;
        project.add_node(NodeKind::Todo, "Todo", [0.0, 0.0]);
        project.nodes.rotate_right(1);
        assert_eq!(story_start(&project), Some(title));
        project.nodes.retain(|node| node.kind != NodeKind::TitlePage);
        assert_eq!(story_start(&project), project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id));
    }

    #[test]
    fn option_redirect_takes_precedence_over_outputs() {
        let mut project = LoreCraftProject::new_empty("test");
        let option = project.add_node(NodeKind::Option, "Option", [0.0, 0.0]);
        let next = project.add_typed_branch(option, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let redirect = project.add_node(NodeKind::End, "End", [0.0, 0.0]);
        project.node_mut(option).unwrap().redirect_target = Some(redirect);
        let targets = navigation_targets(&project, project.node(option).unwrap());
        assert_eq!(targets.iter().map(|(_, id)| *id).collect::<Vec<_>>(), vec![redirect]);
        project.node_mut(option).unwrap().redirect_target = None;
        let targets = navigation_targets(&project, project.node(option).unwrap());
        assert_eq!(targets.iter().map(|(_, id)| *id).collect::<Vec<_>>(), vec![next]);
    }
}
