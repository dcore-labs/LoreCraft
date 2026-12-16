use crate::graph::{LoreCraftProject, NodeKind};
use eframe::egui;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeAction {
    Add,
    Select(u64),
    Center(u64),
    Branch(u64, NodeKind),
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
    reading_mode: bool,
) -> Option<TreeAction> {
    let mut action = None;
    let mut filter = ui.ctx().data(|d| {
        d.get_temp::<String>(egui::Id::new("tree_filter"))
            .unwrap_or_default()
    });
    let row_w = ui.available_width();
    ui.allocate_ui_with_layout(
        egui::vec2(row_w, 24.0),
        egui::Layout::right_to_left(egui::Align::Center),
        |ui| {
            ui.set_max_width(row_w);
            ui.spacing_mut().item_spacing.x = 4.0;
            if ui
                .add_sized(egui::vec2(22.0, 22.0), egui::Button::new("+"))
                .clicked()
                && !reading_mode
            {
                action = Some(TreeAction::Add);
            }
            if !filter.is_empty()
                && ui
                    .add_sized(egui::vec2(22.0, 22.0), egui::Button::new("×"))
                    .clicked()
            {
                filter.clear();
            }
            let input_w = (ui.available_width() - 4.0).max(40.0);
            ui.add_sized(
                [input_w, 22.0],
                egui::TextEdit::singleline(&mut filter)
                    .id(egui::Id::new("tree_filter_input"))
                    .desired_width(input_w)
                    .hint_text(crate::i18n::t(lang, "tree.filter")),
            );
        },
    );
    ui.ctx()
        .data_mut(|d| d.insert_temp(egui::Id::new("tree_filter"), filter.clone()));
    let hidden = if reading_mode {
        project.hidden_in_reading_mode()
    } else {
        HashSet::new()
    };
    ui.spacing_mut().item_spacing.y = 2.0;
    let filter_active = !filter.trim().is_empty();
    let mut visible_in_filter = HashSet::new();
    if filter_active {
        let needle = filter.to_lowercase();
        for node in &project.nodes {
            if node.title.to_lowercase().contains(&needle)
                || node.content.to_lowercase().contains(&needle)
            {
                let mut current = Some(node.id);
                let mut ancestors = HashSet::new();
                while let Some(id) = current {
                    if !ancestors.insert(id) {
                        break;
                    }
                    visible_in_filter.insert(id);
                    current = project.nodes.iter().find_map(|p| {
                        p.outputs
                            .iter()
                            .any(|o| o.target == Some(id))
                            .then_some(p.id)
                    });
                }
            }
        }
    }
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
                .filter(|node| {
                    !hidden.contains(&node.id)
                        && !targeted.contains(&node.id)
                        && (!filter_active || visible_in_filter.contains(&node.id))
                })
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
                    reading_mode,
                    &visible_in_filter,
                    !filter_active,
                );
            }
            // Include disconnected components and cycles after traversing roots.
            for node in &project.nodes {
                if !hidden.contains(&node.id) && !visited.contains(&node.id) {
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
                        reading_mode,
                        &visible_in_filter,
                        !filter_active,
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
    reading_mode: bool,
    matched: &HashSet<u64>,
    show_all: bool,
) {
    if !visited.insert(id) {
        return;
    }
    let Some(node) = project.node(id) else {
        return;
    };
    if reading_mode && project.hidden_in_reading_mode().contains(&id) {
        return;
    }
    if !show_all && !matched.contains(&id) {
        return;
    }
    let children: Vec<u64> = node
        .outputs
        .iter()
        .filter_map(|port| port.target)
        .filter(|target| {
            (!reading_mode || !project.hidden_in_reading_mode().contains(target))
                && (show_all || matched.contains(target))
        })
        .collect();
    let spine = (node.kind == NodeKind::Scene)
        .then(|| {
            children.iter().copied().find(|target| {
                project
                    .node(*target)
                    .is_some_and(|n| matches!(n.kind, NodeKind::Scene | NodeKind::End))
            })
        })
        .flatten();
    let is_collapsed = show_all && collapsed_nodes.contains(&id);
    let (row_rect, row_resp) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::click());
    if active_id == Some(id) {
        ui.painter()
            .rect_filled(row_rect, 3.0, egui::Color32::from_rgb(45, 56, 75));
    } else if row_resp.hovered() {
        ui.painter()
            .rect_filled(row_rect, 3.0, egui::Color32::from_rgb(35, 39, 48));
    }
    let indent_x = row_rect.min.x + 4.0 + depth as f32 * 16.0;
    let arrow_rect =
        egui::Rect::from_min_size(egui::pos2(indent_x, row_rect.min.y), egui::vec2(16.0, 22.0));
    let dot_center = egui::pos2(indent_x + 22.0, row_rect.center().y);
    let text_x = indent_x + 32.0;
    let row_painter = ui.painter().with_clip_rect(row_rect);
    if !children.is_empty() {
        let arrow = if is_collapsed { "▶" } else { "▼" };
        let arrow_response = ui.interact(
            arrow_rect,
            egui::Id::new(("tree_arrow", id)),
            egui::Sense::click(),
        );
        row_painter.text(
            arrow_rect.center(),
            egui::Align2::CENTER_CENTER,
            arrow,
            egui::FontId::proportional(10.0),
            egui::Color32::GRAY,
        );
        if arrow_response.clicked() && show_all {
            if is_collapsed {
                collapsed_nodes.remove(&id);
            } else {
                collapsed_nodes.insert(id);
            }
            *action = Some(TreeAction::ToggleCollapse);
        }
    }
    row_painter.circle_filled(dot_center, 4.0, node.kind.color());
    let kind = node.kind.clone().label(lang);
    let badge_width = 52.0;
    let right_x = row_rect.max.x.min(ui.clip_rect().max.x) - 6.0;
    let text_rect = egui::Rect::from_min_max(
        egui::pos2(text_x, row_rect.min.y),
        egui::pos2(right_x - badge_width - 8.0, row_rect.max.y),
    );
    row_painter.with_clip_rect(text_rect).text(
        egui::pos2(text_x, row_rect.center().y),
        egui::Align2::LEFT_CENTER,
        &node.title,
        egui::FontId::proportional(13.0),
        egui::Color32::from_rgb(215, 218, 225),
    );
    row_painter.text(
        egui::pos2(right_x, row_rect.center().y),
        egui::Align2::RIGHT_CENTER,
        kind,
        egui::FontId::proportional(10.0),
        egui::Color32::GRAY,
    );
    if row_resp.clicked() {
        *action = Some(TreeAction::Select(id));
    }
    row_resp.context_menu(|ui| {
        if ui.button(crate::i18n::t(lang, "tree.center")).clicked() {
            *action = Some(TreeAction::Center(id));
            ui.close_menu();
        }
        ui.menu_button(crate::i18n::t(lang, "tree.branch"), |ui| {
            for kind in [
                NodeKind::Scene,
                NodeKind::Quest,
                NodeKind::Dialogue,
                NodeKind::Lore,
                NodeKind::End,
            ] {
                if ui.button(kind.label(lang)).clicked() {
                    *action = Some(TreeAction::Branch(id, kind));
                    ui.close_menu();
                }
            }
        });
        if project.nodes.len() > 1 && ui.button(crate::i18n::t(lang, "tree.delete")).clicked() {
            *action = Some(TreeAction::Delete(id));
            ui.close_menu();
        }
    });
    let side_branches: Vec<u64> = children
        .iter()
        .copied()
        .filter(|target| Some(*target) != spine)
        .collect();
    if is_collapsed {
        mark_descendants(project, &side_branches, visited);
    } else {
        for target in side_branches {
            if !visited.contains(&target) {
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
                    reading_mode,
                    matched,
                    show_all,
                );
            }
        }
    }
    // Keep the main story visible and at the current depth, even when this
    // scene's side branches are collapsed.
    if let Some(target) = spine {
        if !visited.contains(&target) {
            visit(
                ui,
                project,
                target,
                visited,
                depth,
                active_id,
                action,
                lang,
                collapsed_nodes,
                reading_mode,
                matched,
                show_all,
            );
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
