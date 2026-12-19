use crate::graph::{LoreCraftProject, NodeKind};
use eframe::egui;
use std::collections::HashSet;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeAction {
    Add,
    CreateBranch(u64),
    Select(u64),
    Delete(u64),
    Rename(u64, String),
    StartRename(u64),
    MoveUp(u64),
    MoveDown(u64),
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
    let mut filter = ui.ctx().data(|d| d.get_temp::<String>(egui::Id::new("tree_filter")).unwrap_or_default());
    let row_w = ui.available_width();
    ui.allocate_ui_with_layout(egui::vec2(row_w, 24.0), egui::Layout::right_to_left(egui::Align::Center), |ui| {
        ui.set_max_width(row_w);
        ui.spacing_mut().item_spacing.x = 4.0;
        if ui.add_sized(egui::vec2(22.0, 22.0), egui::Button::new("+")).clicked() && !reading_mode {
            action = Some(TreeAction::Add);
        }
        let input_w = (ui.available_width() - 4.0).max(40.0);
        let (input_rect, _) = ui.allocate_exact_size(egui::vec2(input_w, 22.0), egui::Sense::hover());
        let clear_w = if filter.is_empty() { 0.0 } else { 20.0 };
        ui.put(
            input_rect,
            egui::TextEdit::singleline(&mut filter)
                .id(egui::Id::new("tree_filter_input"))
                .desired_width((input_w - clear_w - 6.0).max(30.0))
                .hint_text(crate::i18n::t(lang, "tree.filter")),
        );
        if !filter.is_empty() {
            let clear_rect = egui::Rect::from_min_size(egui::pos2(input_rect.right() - 22.0, input_rect.top()), egui::vec2(20.0, 22.0));
            if ui.put(clear_rect, egui::Button::new("×").frame(false)).clicked() {
                filter.clear();
            }
        }
    });
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("tree_filter"), filter.clone()));
    let hidden = if reading_mode { project.hidden_in_reading_mode() } else { HashSet::new() };
    ui.spacing_mut().item_spacing.y = 2.0;
    let filter_active = !filter.trim().is_empty();
    let mut visible_in_filter = HashSet::new();
    if filter_active {
        let needle = filter.to_lowercase();
        for node in &project.nodes {
            if node.title.to_lowercase().contains(&needle) || node.content.to_lowercase().contains(&needle) {
                let mut current = Some(node.id);
                let mut ancestors = HashSet::new();
                while let Some(id) = current {
                    if !ancestors.insert(id) {
                        break;
                    }
                    visible_in_filter.insert(id);
                    current = project.nodes.iter().find_map(|p| p.outputs.iter().any(|o| o.target == Some(id)).then_some(p.id));
                }
            }
        }
    }
    egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
        let targeted: HashSet<u64> = project.nodes.iter().flat_map(|node| node.outputs.iter().filter_map(|port| port.target)).collect();
        let roots: Vec<u64> = project
            .nodes
            .iter()
            .filter(|node| !hidden.contains(&node.id) && !targeted.contains(&node.id) && (!filter_active || visible_in_filter.contains(&node.id)))
            .map(|node| node.id)
            .collect();
        let mut visited = HashSet::new();
        let context = TreeContext { project, active_id, lang, hidden: &hidden, matched: &visible_in_filter, show_all: !filter_active };
        for id in roots {
            visit(ui, &context, id, &mut visited, (0, None), &mut action, collapsed_nodes);
        }
        // Include disconnected components and cycles after traversing roots.
        for node in &project.nodes {
            if !hidden.contains(&node.id) && !visited.contains(&node.id) {
                visit(ui, &context, node.id, &mut visited, (0, None), &mut action, collapsed_nodes);
            }
        }
    });
    action
}

struct TreeContext<'a> {
    project: &'a LoreCraftProject,
    active_id: Option<u64>,
    lang: crate::i18n::Lang,
    hidden: &'a HashSet<u64>,
    matched: &'a HashSet<u64>,
    show_all: bool,
}

fn visit(
    ui: &mut egui::Ui,
    context: &TreeContext<'_>,
    id: u64,
    visited: &mut HashSet<u64>,
    depth: (usize, Option<usize>),
    action: &mut Option<TreeAction>,
    collapsed_nodes: &mut HashSet<u64>,
) {
    let (depth, chapter_depth) = depth;
    let TreeContext { project, active_id, lang, hidden, matched, show_all } = *context;
    if !visited.insert(id) {
        return;
    }
    let Some(node) = project.node(id) else {
        return;
    };
    let chapter_depth = if node.kind == NodeKind::Chapter { Some(depth) } else { chapter_depth };
    if hidden.contains(&id) {
        return;
    }
    if !show_all && !matched.contains(&id) {
        return;
    }
    let children: Vec<u64> = node
        .outputs
        .iter()
        .filter_map(|port| port.target)
        .filter(|target| !hidden.contains(target) && (show_all || matched.contains(target)))
        .collect();
    let spine = project.spine_child(node, &children);
    let is_collapsed = show_all && collapsed_nodes.contains(&id);
    let (row_rect, row_resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 22.0), egui::Sense::click());
    if active_id == Some(id) {
        ui.painter().rect_filled(row_rect, 3.0, crate::theme::palette(ui.ctx()).selected);
    } else if node.kind == NodeKind::Chapter {
        ui.painter().rect_filled(row_rect, 3.0, crate::theme::palette(ui.ctx()).chapter_row);
    } else if row_resp.hovered() {
        ui.painter().rect_filled(row_rect, 3.0, crate::theme::palette(ui.ctx()).hover);
    }
    let indent_x = row_rect.min.x + 4.0 + depth as f32 * 16.0;
    let arrow_rect = egui::Rect::from_min_size(egui::pos2(indent_x, row_rect.min.y), egui::vec2(16.0, 22.0));
    let dot_center = egui::pos2(indent_x + 22.0, row_rect.center().y);
    let text_x = indent_x + 32.0;
    let row_painter = ui.painter().with_clip_rect(row_rect);
    let has_side_children = children.iter().any(|target| Some(*target) != spine);
    if has_side_children || (node.kind == NodeKind::Chapter && spine.is_some()) {
        let arrow = if is_collapsed { "▶" } else { "▼" };
        let arrow_response = ui.interact(arrow_rect, egui::Id::new(("tree_arrow", id)), egui::Sense::click());
        row_painter.text(
            arrow_rect.center(),
            egui::Align2::CENTER_CENTER,
            arrow,
            egui::FontId::proportional(10.0),
            crate::theme::palette(ui.ctx()).muted,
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
    row_painter.circle_filled(dot_center, 4.0, crate::theme::palette(ui.ctx()).node_color(node.kind));
    let kind = crate::i18n::node_label(node.kind, lang);
    let muted = crate::theme::palette(ui.ctx()).muted;
    let badge_font = egui::FontId::proportional(10.0);
    let badge_galley = row_painter.layout_no_wrap(kind.to_string(), badge_font, muted);
    let right_x = row_rect.max.x.min(ui.clip_rect().max.x) - 6.0;
    let badge_left = right_x - badge_galley.size().x;
    let title_right = (badge_left - 8.0).max(text_x);
    let text_rect = egui::Rect::from_min_max(egui::pos2(text_x, row_rect.min.y), egui::pos2(title_right, row_rect.max.y));
    let edit_id = egui::Id::new(("tree_rename", id));
    let editing = ui.ctx().data(|d| d.get_temp::<u64>(egui::Id::new("tree_rename_active"))) == Some(id);
    if editing {
        let mut title = ui.ctx().data(|d| d.get_temp::<String>(edit_id)).unwrap_or_else(|| node.title.clone());
        let response = ui.put(
            text_rect,
            egui::TextEdit::singleline(&mut title).id(edit_id).desired_width(text_rect.width()).font(egui::FontId::proportional(13.0)),
        );
        if ui.ctx().data(|d| d.get_temp::<bool>(egui::Id::new("tree_rename_focus")).unwrap_or(false)) {
            response.request_focus();
            ui.ctx().data_mut(|d| d.insert_temp(egui::Id::new("tree_rename_focus"), false));
        }
        let (enter, escape) = ui.input(|i| (i.key_pressed(egui::Key::Enter), i.key_pressed(egui::Key::Escape)));
        let lost_focus = response.lost_focus();
        ui.ctx().data_mut(|d| d.insert_temp(edit_id, title.clone()));
        if escape {
            ui.ctx().data_mut(|d| {
                d.remove::<u64>(egui::Id::new("tree_rename_active"));
                d.remove::<String>(edit_id);
            });
        } else if (enter || lost_focus) && !title.trim().is_empty() {
            *action = Some(TreeAction::Rename(id, title.trim().to_string()));
            ui.ctx().data_mut(|d| {
                d.remove::<u64>(egui::Id::new("tree_rename_active"));
                d.remove::<String>(edit_id);
            });
        }
    } else {
        let title_color = crate::theme::palette(ui.ctx()).text;
        let title_font = egui::FontId::proportional(13.0);
        let mut title_job = egui::text::LayoutJob::simple_singleline(node.title.clone(), title_font, title_color);
        title_job.wrap = egui::text::TextWrapping::truncate_at_width(text_rect.width().max(0.0));
        let title_galley = row_painter.layout_job(title_job);
        row_painter.galley(egui::pos2(text_x, row_rect.center().y - title_galley.size().y * 0.5), title_galley, title_color);
    }
    row_painter.galley(egui::pos2(badge_left, row_rect.center().y - badge_galley.size().y * 0.5), badge_galley, muted);
    if row_resp.clicked() {
        *action = Some(TreeAction::Select(id));
    }
    if row_resp.double_clicked() {
        *action = Some(TreeAction::StartRename(id));
    }
    row_resp.context_menu(|ui| {
        if ui.button(crate::i18n::t(lang, "tree.branch")).clicked() {
            *action = Some(TreeAction::CreateBranch(id));
            ui.close_menu();
        }
        if ui.button(crate::i18n::t(lang, "tree.rename")).clicked() {
            *action = Some(TreeAction::StartRename(id));
            ui.close_menu();
        }
        if project.parent_of(id).is_some() {
            ui.separator();
            if ui.add_enabled(project.can_move_node_up(id), egui::Button::new(crate::i18n::t(lang, "tree.move_up"))).clicked() {
                *action = Some(TreeAction::MoveUp(id));
                ui.close_menu();
            }
            if ui.add_enabled(project.can_move_node_down(id), egui::Button::new(crate::i18n::t(lang, "tree.move_down"))).clicked() {
                *action = Some(TreeAction::MoveDown(id));
                ui.close_menu();
            }
            ui.separator();
        }
        if project.can_delete_node(id) && ui.button(crate::i18n::t(lang, "tree.delete")).clicked() {
            *action = Some(TreeAction::Delete(id));
            ui.close_menu();
        }
    });
    if node.kind == NodeKind::TitlePage && children.len() >= 2 {
        if is_collapsed {
            mark_descendants(project, &children, visited);
        } else {
            for target in children {
                visit(ui, context, target, visited, (depth + 1, chapter_depth), action, collapsed_nodes);
            }
        }
        return;
    }
    let side_branches: Vec<u64> = children.iter().copied().filter(|target| Some(*target) != spine).collect();
    let mut reserved = Vec::new();
    let mut next = spine;
    while let Some(target) = next {
        if !visited.insert(target) {
            break;
        }
        reserved.push(target);
        next = project.node(target).and_then(|child| {
            let kids: Vec<_> =
                child.outputs.iter().filter_map(|port| port.target).filter(|id| !hidden.contains(id) && (show_all || matched.contains(id))).collect();
            project.spine_child(child, &kids)
        });
    }
    if is_collapsed {
        mark_descendants(project, &side_branches, visited);
    } else {
        for target in side_branches {
            if !visited.contains(&target) {
                visit(ui, context, target, visited, (depth + 1, chapter_depth), action, collapsed_nodes);
            }
        }
    }
    for target in reserved {
        visited.remove(&target);
    }
    if is_collapsed && node.kind == NodeKind::Chapter {
        if let Some(next_chapter) = spine.and_then(|target| mark_chapter_span(project, target, visited)) {
            visit(ui, context, next_chapter, visited, (chapter_depth.unwrap_or(depth), chapter_depth), action, collapsed_nodes);
        }
    }
    // Keep the main story visible and at the current depth, even when this
    // scene's side branches are collapsed.
    if let Some(target) = spine {
        if !visited.contains(&target) {
            let target_depth = match project.node(target).map(|n| n.kind) {
                Some(NodeKind::Chapter) => chapter_depth.unwrap_or(depth + usize::from(node.kind == NodeKind::TitlePage)),
                _ if node.kind == NodeKind::TitlePage => depth + 1,
                _ => depth,
            };
            visit(ui, context, target, visited, (target_depth, chapter_depth), action, collapsed_nodes);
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

fn mark_chapter_span(project: &LoreCraftProject, mut id: u64, visited: &mut HashSet<u64>) -> Option<u64> {
    let mut seen = HashSet::new();
    while seen.insert(id) {
        let node = project.node(id)?;
        if node.kind == NodeKind::Chapter {
            return Some(id);
        }
        visited.insert(id);
        let children: Vec<u64> = node.outputs.iter().filter_map(|port| port.target).collect();
        let next = project.spine_child(node, &children);
        let side: Vec<u64> = children.into_iter().filter(|target| Some(*target) != next).collect();
        mark_descendants(project, &side, visited);
        id = next?;
    }
    None
}
