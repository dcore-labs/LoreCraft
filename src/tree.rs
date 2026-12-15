use crate::graph::LoreCraftProject;
use eframe::egui;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeAction {
    Select(u64),
    Center(u64),
    Branch(u64),
    Delete(u64),
    ToggleCollapse,
}

/// Draws the node hierarchy and returns the action requested by the user.
pub fn show(
    ui: &mut egui::Ui,
    project: &LoreCraftProject,
    active_id: Option<u64>,
    lang: crate::i18n::Lang,
    collapsed_nodes: &mut HashSet<u64>,
) -> Option<TreeAction> {
    let mut action = None;
    ui.spacing_mut().item_spacing.y = 2.0;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let targeted: HashSet<u64> = project
                .nodes
                .iter()
                .flat_map(|node| node.outputs.iter().filter_map(|port| port.target))
                .collect();
            let roots: Vec<u64> = project
                .nodes
                .iter()
                .filter(|node| !targeted.contains(&node.id))
                .map(|node| node.id)
                .collect();
            let mut visited = HashSet::new();
            for id in roots {
                visit(
                    ui,
                    project,
                    id,
                    &mut visited,
                    0,
                    active_id,
                    &mut action,
                    lang,
                    collapsed_nodes,
                );
            }
            // Include disconnected components and cycles after traversing roots.
            for node in &project.nodes {
                if !visited.contains(&node.id) {
                    visit(
                        ui,
                        project,
                        node.id,
                        &mut visited,
                        0,
                        active_id,
                        &mut action,
                        lang,
                        collapsed_nodes,
                    );
                }
            }
        });
    action
}

fn visit(
    ui: &mut egui::Ui,
    project: &LoreCraftProject,
    id: u64,
    visited: &mut HashSet<u64>,
    depth: usize,
    active_id: Option<u64>,
    action: &mut Option<TreeAction>,
    lang: crate::i18n::Lang,
    collapsed_nodes: &mut HashSet<u64>,
) {
    if !visited.insert(id) {
        return;
    }
    let Some(node) = project.node(id) else {
        return;
    };
    let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
    let is_collapsed = collapsed_nodes.contains(&id);
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 11.0);
        if children.is_empty() {
            ui.add_space(16.0);
        } else {
            let arrow = if is_collapsed { "▶" } else { "▼" };
            if ui
                .add_sized([16.0, 18.0], egui::Button::new(arrow).frame(false))
                .clicked()
            {
                if is_collapsed {
                    collapsed_nodes.remove(&id);
                } else {
                    collapsed_nodes.insert(id);
                }
                *action = Some(TreeAction::ToggleCollapse);
            }
        }
        let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 4.0, node.kind.clone().color());
        let label = format!("{} ({})", node.title, node.kind.clone().label(lang));
        let response = ui.add_sized(
            [ui.available_width(), 18.0],
            egui::Label::new(label)
                .truncate()
                .selectable(active_id == Some(id))
                .sense(egui::Sense::click()),
        );
        if response.clicked() {
            *action = Some(TreeAction::Select(id));
        }
        response.context_menu(|ui| {
            if ui.button(crate::i18n::t(lang, "tree.center")).clicked() {
                *action = Some(TreeAction::Center(id));
                ui.close_menu();
            }
            if ui.button(crate::i18n::t(lang, "tree.branch")).clicked() {
                *action = Some(TreeAction::Branch(id));
                ui.close_menu();
            }
            if project.nodes.len() > 1 && ui.button(crate::i18n::t(lang, "tree.delete")).clicked() {
                *action = Some(TreeAction::Delete(id));
                ui.close_menu();
            }
        });
    });
    if is_collapsed {
        mark_descendants(project, &children, visited);
        return;
    }
    for port in &node.outputs {
        if let Some(target) = port.target {
            if visited.contains(&target) {
                ui.horizontal(|ui| {
                    ui.add_space((depth + 1) as f32 * 11.0);
                    ui.add_sized(
                        [ui.available_width(), 16.0],
                        egui::Label::new(egui::RichText::new(format!(
                            "-> {} ({})",
                            port.label,
                            crate::i18n::t(lang, "tree.already_above")
                        ))
                        .small()
                        .color(egui::Color32::GRAY))
                        .truncate(),
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    ui.add_space((depth + 1) as f32 * 11.0);
                    ui.add_sized(
                        [ui.available_width(), 16.0],
                        egui::Label::new(egui::RichText::new(format!("-> {}", port.label)).small())
                            .truncate(),
                    );
                });
                visit(
                    ui,
                    project,
                    target,
                    visited,
                    depth + 1,
                    active_id,
                    action,
                    lang,
                    collapsed_nodes,
                );
            }
        }
    }
}

fn mark_descendants(project: &LoreCraftProject, ids: &[u64], visited: &mut HashSet<u64>) {
    for id in ids {
        if !visited.insert(*id) {
            continue;
        }
        if let Some(node) = project.node(*id) {
            let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
            mark_descendants(project, &children, visited);
        }
    }
}
