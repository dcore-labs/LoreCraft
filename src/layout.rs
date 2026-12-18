use crate::graph::LoreCraftProject;
use crate::node_ui::{WING_GAP, WING_W};
use std::collections::{HashMap, HashSet};

const H_GAP: f32 = 48.0;
const V_GAP: f32 = 64.0;
const DEFAULT_CARD_H: f32 = 130.0;

pub fn auto_layout(project: &mut LoreCraftProject, reading_mode: bool) {
    auto_layout_with_heights(project, &HashMap::new(), reading_mode);
}

pub fn auto_layout_with_heights(project: &mut LoreCraftProject, heights: &HashMap<u64, f32>, reading_mode: bool) {
    auto_layout_filtered(project, heights, &HashSet::new(), reading_mode);
}

pub fn auto_layout_filtered(project: &mut LoreCraftProject, heights: &HashMap<u64, f32>, hidden: &HashSet<u64>, reading_mode: bool) {
    let ids: HashSet<u64> = project.nodes.iter().map(|node| node.id).filter(|id| !hidden.contains(id)).collect();
    let mut incoming = HashSet::new();
    for node in &project.nodes {
        for output in &node.outputs {
            if let Some(target) = output.target.filter(|id| ids.contains(id)) {
                incoming.insert(target);
            }
        }
    }
    let roots: Vec<u64> = project.nodes.iter().map(|n| n.id).filter(|id| ids.contains(id) && !incoming.contains(id)).collect();
    let mut visited = HashSet::new();
    let mut positions = HashMap::new();
    let mut root_x = 0.0;
    for id in roots.into_iter().chain(project.nodes.iter().map(|n| n.id).filter(|id| ids.contains(id))) {
        if visited.contains(&id) {
            continue;
        }
        let width = subtree_width(id, project, &ids, reading_mode, &mut HashSet::new());
        let mut context = Placement { project, ids: &ids, heights, reading_mode, visited: &mut visited, positions: &mut positions };
        place(id, root_x, 0.0, &mut context);
        root_x += width + H_GAP;
    }
    for node in &mut project.nodes {
        if let Some(pos) = positions.get(&node.id) {
            node.pos = *pos;
        }
    }
}

fn children(id: u64, project: &LoreCraftProject, ids: &HashSet<u64>) -> Vec<u64> {
    project.node(id).into_iter().flat_map(|n| n.outputs.iter()).filter_map(|p| p.target.filter(|target| ids.contains(target))).collect()
}

fn split_children(id: u64, project: &LoreCraftProject, ids: &HashSet<u64>) -> (Option<u64>, Vec<u64>) {
    let kids = children(id, project, ids);
    let spine_child = project.node(id).and_then(|node| project.spine_child(node, &kids));
    let sides = kids.into_iter().filter(|child| Some(*child) != spine_child).collect();
    (spine_child, sides)
}

fn subtree_width(id: u64, project: &LoreCraftProject, ids: &HashSet<u64>, reading_mode: bool, path: &mut HashSet<u64>) -> f32 {
    if !path.insert(id) {
        return node_width(project, id) + left_extra(project, id, reading_mode) + right_extra(project, id, reading_mode);
    }
    let (spine, sides) = split_children(id, project, ids);
    let side_width: f32 = sides.iter().map(|child| subtree_width(*child, project, ids, reading_mode, path) + H_GAP).sum();
    let spine_width = spine
        .map(|child| subtree_width(child, project, ids, reading_mode, path))
        .unwrap_or(node_width(project, id) + left_extra(project, id, reading_mode) + right_extra(project, id, reading_mode));
    path.remove(&id);
    (node_width(project, id) + left_extra(project, id, reading_mode) + right_extra(project, id, reading_mode) + side_width).max(spine_width)
}

fn left_extra(project: &LoreCraftProject, id: u64, reading_mode: bool) -> f32 {
    project.node(id).filter(|node| node.has_left_wing(reading_mode)).map(|_| WING_GAP + WING_W).unwrap_or(0.0)
}

fn right_extra(project: &LoreCraftProject, id: u64, reading_mode: bool) -> f32 {
    project.node(id).filter(|node| node.has_right_wing(reading_mode)).map(|_| WING_GAP + WING_W).unwrap_or(0.0)
}

fn node_width(project: &LoreCraftProject, id: u64) -> f32 {
    project.node(id).map(|n| n.width.clamp(160.0, 720.0).max(if n.kind == crate::graph::NodeKind::Chapter { 320.0 } else { 0.0 })).unwrap_or(240.0)
}

struct Placement<'a> {
    project: &'a LoreCraftProject,
    ids: &'a HashSet<u64>,
    heights: &'a HashMap<u64, f32>,
    reading_mode: bool,
    visited: &'a mut HashSet<u64>,
    positions: &'a mut HashMap<u64, [f32; 2]>,
}

fn place(id: u64, x: f32, y: f32, context: &mut Placement<'_>) -> f32 {
    let project = context.project;
    let ids = context.ids;
    let heights = context.heights;
    let reading_mode = context.reading_mode;
    if !context.visited.insert(id) {
        return context.positions.get(&id).map(|pos| pos[1] + heights.get(&id).copied().unwrap_or(DEFAULT_CARD_H).max(DEFAULT_CARD_H)).unwrap_or(y);
    }
    context.positions.insert(id, [x, y]);
    let (spine, sides) = split_children(id, project, ids);
    let bottom = y + heights.get(&id).copied().unwrap_or(DEFAULT_CARD_H).max(DEFAULT_CARD_H);
    // Keep side branches from placing shared spine descendants first.
    let mut reserved = Vec::new();
    let mut next = spine;
    while let Some(child) = next {
        if !context.visited.insert(child) {
            break;
        }
        reserved.push(child);
        next = split_children(child, project, ids).0;
    }
    let mut side_x = x + node_width(project, id) + right_extra(project, id, reading_mode) + H_GAP;
    let mut max_bottom_y = bottom;
    for child in sides {
        let child_left = left_extra(project, child, reading_mode);
        let width = subtree_width(child, project, ids, reading_mode, &mut HashSet::new());
        max_bottom_y = max_bottom_y.max(place(child, side_x + child_left, bottom + 40.0, context));
        side_x += width + H_GAP;
    }
    for child in reserved {
        context.visited.remove(&child);
    }
    if let Some(child) = spine {
        let parent_width = node_width(project, id);
        let child_width = node_width(project, child);
        let child_x = x + (parent_width - child_width) * 0.5;
        max_bottom_y = max_bottom_y.max(place(child, child_x, max_bottom_y + V_GAP, context));
    }
    max_bottom_y
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{LoreCraftProject, NodeKind, OutputPort};

    fn connect(project: &mut LoreCraftProject, from: u64, to: u64) {
        let id = project.alloc_id();
        project.node_mut(from).unwrap().outputs.push(OutputPort { id, label: String::new(), target: Some(to) });
    }

    #[test]
    fn deleting_choice_keeps_reparented_scene_on_spine() {
        let mut project = LoreCraftProject::new_empty("test");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let choice = project.add_typed_branch(parent, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let option = project.node(choice).unwrap().outputs[0].target.unwrap();
        let quest = project.add_typed_branch(option, NodeKind::Quest, 300.0, "Branch", "Quest").unwrap();
        let scene = project.add_typed_branch(option, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        connect(&mut project, quest, scene);
        assert!(project.delete_node(choice));
        auto_layout(&mut project, false);
        let parent_node = project.node(parent).unwrap();
        let scene_node = project.node(scene).unwrap();
        let center = |node: &crate::graph::GraphNode| node.pos[0] + node.width.clamp(160.0, 720.0) * 0.5;
        assert_eq!(center(parent_node), center(scene_node));
        assert!(scene_node.pos[1] > parent_node.pos[1]);
        assert!(project.node(quest).is_some());
    }

    #[test]
    fn deleting_nested_choice_promotes_scene_under_option() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let choice = project.add_typed_branch(scene, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let option = project.node(choice).unwrap().outputs[0].target.unwrap();
        let nested = project.add_typed_branch(option, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let nested_option = project.node(nested).unwrap().outputs[0].target.unwrap();
        let continuation = project.add_typed_branch(nested_option, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        assert!(project.delete_node(nested));
        let parent = project.node(option).unwrap();
        assert_eq!(project.spine_child(parent, &[continuation]), Some(continuation));
        auto_layout(&mut project, false);
        let parent = project.node(option).unwrap();
        let child = project.node(continuation).unwrap();
        assert_eq!(parent.pos[0] + parent.width * 0.5, child.pos[0] + child.width * 0.5);
        assert!(child.pos[1] > parent.pos[1]);
    }

    #[test]
    fn scene_spine_stays_vertical_when_quest_is_attached() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene1 = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let scene2 = project.add_node(NodeKind::Scene, "scene 2", [0.0, 0.0]);
        let end = project.add_node(NodeKind::End, "end", [0.0, 0.0]);
        let quest = project.add_node(NodeKind::Quest, "quest", [0.0, 0.0]);
        connect(&mut project, scene1, quest);
        connect(&mut project, scene1, scene2);
        connect(&mut project, scene2, end);
        auto_layout(&mut project, false);
        let p1 = project.node(scene1).unwrap().pos;
        let p2 = project.node(scene2).unwrap().pos;
        let pe = project.node(end).unwrap().pos;
        let pq = project.node(quest).unwrap().pos;
        assert_eq!(p1[0], p2[0]);
        assert_eq!(p2[0], pe[0]);
        assert!(pq[0] > p1[0]);
    }

    #[test]
    fn state_node_stays_on_the_main_spine() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let state = project.add_node(NodeKind::State, "state", [0.0, 0.0]);
        let end = project.add_node(NodeKind::End, "end", [0.0, 0.0]);
        connect(&mut project, scene, state);
        connect(&mut project, state, end);
        auto_layout(&mut project, false);
        let scene_pos = project.node(scene).unwrap().pos;
        let state_pos = project.node(state).unwrap().pos;
        let end_pos = project.node(end).unwrap().pos;
        assert_eq!(scene_pos[0], state_pos[0]);
        assert_eq!(state_pos[0], end_pos[0]);
        assert!(scene_pos[1] < state_pos[1] && state_pos[1] < end_pos[1]);
    }

    #[test]
    fn chapter_and_scene_spine_nodes_share_a_center_line() {
        let mut project = LoreCraftProject::new_empty("test");
        let title_page = project.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).unwrap().id;
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let chapter = project.add_node(NodeKind::Chapter, "chapter", [0.0, 0.0]);
        let state = project.add_node(NodeKind::State, "state", [0.0, 0.0]);
        project.node_mut(title_page).unwrap().outputs[0].target = Some(chapter);
        connect(&mut project, chapter, scene);
        connect(&mut project, scene, state);
        auto_layout(&mut project, false);
        let expected_center = project.node(title_page).unwrap().pos[0] + 120.0;
        for id in [title_page, chapter, scene, state] {
            let node = project.node(id).unwrap();
            let width = node.width.clamp(160.0, 720.0).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 });
            assert_eq!(node.pos[0] + width * 0.5, expected_center);
        }
    }

    #[test]
    fn next_scene_is_below_the_full_side_subtree() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene1 = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let scene2 = project.add_node(NodeKind::Scene, "scene 2", [0.0, 0.0]);
        let scene3 = project.add_node(NodeKind::Scene, "scene 3", [0.0, 0.0]);
        let dialogue = project.add_node(NodeKind::Choice, "dialogue", [0.0, 0.0]);
        let child = project.add_node(NodeKind::Quest, "child", [0.0, 0.0]);
        connect(&mut project, scene1, scene2);
        connect(&mut project, scene2, dialogue);
        connect(&mut project, dialogue, child);
        connect(&mut project, scene2, scene3);
        auto_layout(&mut project, false);
        let p1 = project.node(scene1).unwrap().pos;
        let p2 = project.node(scene2).unwrap().pos;
        let p3 = project.node(scene3).unwrap().pos;
        let child_pos = project.node(child).unwrap().pos;
        assert_eq!(p1[0], 0.0);
        assert_eq!(p2[0], 0.0);
        assert_eq!(p3[0], 0.0);
        assert!(p3[1] >= child_pos[1] + DEFAULT_CARD_H + V_GAP);
    }

    #[test]
    fn branching_cycle_layout_does_not_overlap_or_panic() {
        let mut project = LoreCraftProject::new_empty("test");
        let root = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let left = project.add_node(NodeKind::Quest, "left", [0.0, 0.0]);
        let right = project.add_node(NodeKind::Choice, "right", [0.0, 0.0]);
        let leaf = project.add_node(NodeKind::Scene, "leaf", [0.0, 0.0]);
        connect(&mut project, root, left);
        connect(&mut project, root, right);
        connect(&mut project, left, leaf);
        connect(&mut project, leaf, root);
        auto_layout(&mut project, false);
        for i in 0..project.nodes.len() {
            for other in &project.nodes[i + 1..] {
                let a = project.nodes[i].pos;
                let b = other.pos;
                assert!(
                    a[0] + node_width(&project, project.nodes[i].id) <= b[0]
                        || b[0] + node_width(&project, other.id) <= a[0]
                        || (a[1] - b[1]).abs() >= DEFAULT_CARD_H + V_GAP
                );
            }
        }
    }
}
