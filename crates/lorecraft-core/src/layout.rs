use crate::graph::{GraphNode, LoreCraftProject, NodeKind, OptionMode};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug)]
pub struct LayoutMetrics {
    pub wing_width: f32,
    pub wing_gap: f32,
}

const H_GAP: f32 = 48.0;
const V_GAP: f32 = 64.0;
pub const DEFAULT_CARD_H: f32 = 130.0;

pub fn auto_layout(project: &mut LoreCraftProject, reading_mode: bool, metrics: LayoutMetrics) {
    auto_layout_with_heights(project, &HashMap::new(), reading_mode, metrics);
}

pub fn auto_layout_with_heights(project: &mut LoreCraftProject, heights: &HashMap<u64, f32>, reading_mode: bool, metrics: LayoutMetrics) {
    auto_layout_filtered(project, heights, &HashSet::new(), reading_mode, metrics);
}

struct LayoutNode {
    width: f32,
    left: f32,
    right: f32,
    height: f32,
    spine: Option<usize>,
    sides: Vec<usize>,
    parallel: Vec<usize>,
    attached: Vec<usize>,
}

fn card_width(node: &GraphNode) -> f32 {
    node.width.clamp(160.0, 720.0).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 })
}

fn layout_nodes(
    project: &LoreCraftProject,
    heights: &HashMap<u64, f32>,
    hidden: &HashSet<u64>,
    reading: bool,
    metrics: LayoutMetrics,
) -> Vec<LayoutNode> {
    let index: HashMap<_, _> = project.nodes.iter().enumerate().map(|(i, node)| (node.id, i)).collect();
    project
        .nodes
        .iter()
        .map(|node| {
            let mut seen = HashSet::new();
            let kids: Vec<_> = node
                .outputs
                .iter()
                .filter_map(|port| port.target)
                .filter(|id| !hidden.contains(id) && seen.insert(*id))
                .filter_map(|id| index.get(&id).copied())
                .collect();
            let (attached, kids): (Vec<_>, Vec<_>) = kids.into_iter().partition(|&i| project.nodes[i].kind.is_attached());
            let find = |predicate: &dyn Fn(&GraphNode) -> bool| kids.iter().copied().find(|i| predicate(&project.nodes[*i]));
            let parallel_acts = node.kind == NodeKind::TitlePage && kids.len() >= 2;
            let spine = if node.kind == NodeKind::Choice {
                node.primary_option_id
                    .filter(|id| kids.iter().any(|index| project.nodes[*index].id == *id && project.nodes[*index].kind == NodeKind::Option))
                    .and_then(|id| project.nodes.iter().position(|candidate| candidate.id == id))
                    .or_else(|| find(&|n| n.kind == NodeKind::Option && n.option_mode == OptionMode::Merge))
                    .or_else(|| find(&|n| n.kind == NodeKind::Option))
                    .or_else(|| find(&|n| n.kind.is_spine()))
            } else {
                find(&|n| n.kind.is_spine() && n.kind != NodeKind::Choice).or_else(|| find(&|n| n.kind == NodeKind::Choice))
            };
            let (spine, sides, parallel) =
                if parallel_acts { (None, Vec::new(), kids) } else { (spine, kids.into_iter().filter(|i| Some(*i) != spine).collect(), Vec::new()) };
            LayoutNode {
                width: card_width(node),
                left: if node.has_left_wing(reading) { metrics.wing_gap + metrics.wing_width } else { 0.0 },
                right: if node.has_right_wing(reading) { metrics.wing_gap + metrics.wing_width } else { 0.0 },
                height: heights.get(&node.id).copied().unwrap_or(DEFAULT_CARD_H).max(DEFAULT_CARD_H),
                spine,
                sides,
                parallel,
                attached,
            }
        })
        .collect()
}

fn subtree_widths(nodes: &[LayoutNode], edges: &[LayoutEdges]) -> Vec<f32> {
    let base: Vec<_> = nodes.iter().map(|n| n.width + n.left + n.right).collect();
    let mut widths = base.clone();
    let mut state = vec![0u8; nodes.len()];
    for root in 0..nodes.len() {
        let mut stack = vec![(root, false)];
        while let Some((i, finish)) = stack.pop() {
            if finish {
                let sides: f32 = edges[i].sides.iter().map(|&child| (if state[child] == 2 { widths[child] } else { base[child] }) + H_GAP).sum();
                let attached: f32 =
                    edges[i].attached.iter().map(|&child| (if state[child] == 2 { widths[child] } else { base[child] }) + H_GAP).sum();
                let spine = edges[i].spine.map(|child| if state[child] == 2 { widths[child] } else { base[child] }).unwrap_or(base[i]);
                let parallel: f32 =
                    edges[i].parallel.iter().map(|&child| widths[child]).sum::<f32>() + H_GAP * edges[i].parallel.len().saturating_sub(1) as f32;
                widths[i] = (base[i] + sides.max(attached)).max(spine).max(parallel);
                state[i] = 2;
            } else if state[i] == 0 {
                state[i] = 1;
                stack.push((i, true));
                stack.extend(edges[i].sides.iter().rev().map(|&child| (child, false)));
                stack.extend(edges[i].attached.iter().rev().map(|&child| (child, false)));
                stack.extend(edges[i].parallel.iter().rev().map(|&child| (child, false)));
                if let Some(child) = edges[i].spine {
                    stack.push((child, false));
                }
            }
        }
    }
    widths
}

#[derive(Default)]
struct LayoutEdges {
    spine: Option<usize>,
    sides: Vec<usize>,
    parallel: Vec<usize>,
    attached: Vec<usize>,
}

#[derive(Clone, Copy)]
enum LinkKind {
    Side,
    Parallel,
    Attached,
}

fn collect_spine_targets(child: usize, spine_subtree: &HashSet<usize>, nodes: &[LayoutNode]) -> Vec<usize> {
    let mut visited = HashSet::new();
    let mut targets = Vec::new();
    let mut stack = vec![child];
    while let Some(curr) = stack.pop() {
        if spine_subtree.contains(&curr) {
            targets.push(curr);
            continue;
        }
        if visited.insert(curr) {
            if let Some(s) = nodes[curr].spine {
                stack.push(s);
            }
            stack.extend(&nodes[curr].sides);
            stack.extend(&nodes[curr].parallel);
            stack.extend(&nodes[curr].attached);
        }
    }
    targets
}
fn layout_forest(nodes: &[LayoutNode], visible: &[bool]) -> (Vec<usize>, Vec<LayoutEdges>) {
    let mut incoming = vec![false; nodes.len()];
    for (_, node) in nodes.iter().enumerate().filter(|(i, _)| visible[*i]) {
        for child in node.spine.iter().chain(&node.sides).chain(&node.parallel).chain(&node.attached) {
            incoming[*child] = true;
        }
    }
    let mut claimed = vec![false; nodes.len()];
    let mut edges: Vec<LayoutEdges> = (0..nodes.len()).map(|_| LayoutEdges::default()).collect();
    let mut roots = Vec::new();
    let candidates = (0..nodes.len()).filter(|&i| visible[i] && !incoming[i]).chain(0..nodes.len());
    for root in candidates {
        if !visible[root] || claimed[root] {
            continue;
        }
        roots.push(root);
        let mut tasks: Vec<(usize, Option<(usize, LinkKind)>)> = vec![(root, None)];
        while let Some((start, parent)) = tasks.pop() {
            if claimed[start] {
                continue;
            }
            if let Some((parent, kind)) = parent {
                match kind {
                    LinkKind::Parallel => edges[parent].parallel.push(start),
                    LinkKind::Attached => edges[parent].attached.push(start),
                    LinkKind::Side => edges[parent].sides.push(start),
                }
            }
            let mut current = Some(start);
            let mut sides = Vec::new();
            while let Some(i) = current {
                claimed[i] = true;
                sides.extend(nodes[i].sides.iter().map(|&child| (child, Some((i, LinkKind::Side)))));
                sides.extend(nodes[i].attached.iter().map(|&child| (child, Some((i, LinkKind::Attached)))));
                sides.extend(nodes[i].parallel.iter().map(|&child| (child, Some((i, LinkKind::Parallel)))));
                current = nodes[i].spine.filter(|&child| !claimed[child]);
                edges[i].spine = current;
            }
            tasks.extend(sides.into_iter().rev());
        }
    }
    (roots, edges)
}

struct PlaceFrame {
    node: usize,
    x: f32,
    side_x: f32,
    spine_bottom: f32,
    total_bottom: f32,
    child_y: f32,
    next_side: usize,
    spine_subtree: HashSet<usize>,
}

enum PlaceTask {
    Enter(usize, f32, f32),
    Sides(PlaceFrame),
    AfterSide(PlaceFrame),
    AfterSpine(f32),
    Parallel(ParallelFrame),
    AfterParallel(ParallelFrame),
    RestoreBottom(f32),
}

struct ParallelFrame {
    node: usize,
    next: usize,
    x: f32,
    y: f32,
    bottom: f32,
    placed: Vec<bool>,
}

fn place(root: usize, x: f32, nodes: &[LayoutNode], edges: &[LayoutEdges], widths: &[f32], positions: &mut [Option<[f32; 2]>]) {
    let mut tasks = vec![PlaceTask::Enter(root, x, 0.0)];
    let mut bottom: f32 = 0.0;
    let mut min_y = vec![f32::NEG_INFINITY; nodes.len()];
    while let Some(task) = tasks.pop() {
        match task {
            PlaceTask::Enter(i, x, y) => {
                let y = y.max(min_y[i]);
                if !edges[i].parallel.is_empty() {
                    let card_x = x + nodes[i].left;
                    positions[i] = Some([card_x, y]);
                    let mut attached_x = card_x + nodes[i].width + nodes[i].right + H_GAP;
                    for &child in &edges[i].attached {
                        positions[child] = Some([attached_x + nodes[child].left, y]);
                        attached_x += widths[child] + H_GAP;
                    }
                    tasks.push(PlaceTask::Parallel(ParallelFrame {
                        node: i,
                        next: 0,
                        x,
                        y: y + nodes[i].height + V_GAP,
                        bottom: y + nodes[i].height,
                        placed: Vec::new(),
                    }));
                    continue;
                }
                positions[i] = Some([x, y]);
                let parent_bottom = y + nodes[i].height;
                let attached_bottom = edges[i].attached.iter().map(|&child| y + nodes[child].height).fold(parent_bottom, f32::max);
                // Keep spine children below tall attached cards too, so they never overlap.
                let subtree_bottom = parent_bottom.max(attached_bottom);
                let spine_subtree = if let Some(spine_idx) = edges[i].spine {
                    let mut set = HashSet::new();
                    let mut stack = vec![spine_idx];
                    while let Some(curr) = stack.pop() {
                        if set.insert(curr) {
                            if let Some(s) = edges[curr].spine {
                                stack.push(s);
                            }
                            stack.extend(&edges[curr].sides);
                            stack.extend(&edges[curr].parallel);
                            stack.extend(&edges[curr].attached);
                        }
                    }
                    set
                } else {
                    HashSet::new()
                };
                tasks.push(PlaceTask::Sides(PlaceFrame {
                    node: i,
                    x,
                    side_x: x + nodes[i].width + nodes[i].right + H_GAP,
                    spine_bottom: subtree_bottom,
                    total_bottom: subtree_bottom,
                    child_y: attached_bottom + 40.0,
                    next_side: 0,
                    spine_subtree,
                }));
                if !edges[i].attached.is_empty() {
                    let mut attached_x = x + nodes[i].width + nodes[i].right + H_GAP;
                    let mut attached = Vec::new();
                    for &child in &edges[i].attached {
                        attached.push((child, attached_x + nodes[child].left));
                        attached_x += widths[child] + H_GAP;
                    }
                    tasks.push(PlaceTask::RestoreBottom(parent_bottom));
                    for (child, child_x) in attached.into_iter().rev() {
                        tasks.push(PlaceTask::Enter(child, child_x, y));
                    }
                }
            }
            PlaceTask::Sides(mut frame) => {
                let i = frame.node;
                if let Some(&child) = edges[i].sides.get(frame.next_side) {
                    let x = frame.side_x + nodes[child].left;
                    let y = frame.child_y;
                    frame.side_x += widths[child] + H_GAP;
                    frame.next_side += 1;
                    tasks.push(PlaceTask::AfterSide(frame));
                    tasks.push(PlaceTask::Enter(child, x, y));
                } else if let Some(child) = edges[i].spine {
                    let x = frame.x + (nodes[i].width - nodes[child].width) * 0.5;
                    let y = frame.spine_bottom + V_GAP;
                    tasks.push(PlaceTask::AfterSpine(frame.total_bottom));
                    tasks.push(PlaceTask::Enter(child, x, y));
                } else {
                    bottom = frame.total_bottom;
                }
            }
            PlaceTask::AfterSide(mut frame) => {
                let side_child = edges[frame.node].sides[frame.next_side - 1];
                let targets = collect_spine_targets(side_child, &frame.spine_subtree, nodes);
                let required_y = bottom + V_GAP;
                for target in targets {
                    min_y[target] = min_y[target].max(required_y);
                }
                frame.total_bottom = frame.total_bottom.max(bottom);
                tasks.push(PlaceTask::Sides(frame));
            }
            PlaceTask::AfterSpine(previous) => bottom = bottom.max(previous),
            PlaceTask::Parallel(mut frame) => {
                if let Some(&child) = edges[frame.node].parallel.get(frame.next) {
                    let x = frame.x + nodes[child].left;
                    let y = frame.y;
                    frame.placed = positions.iter().map(Option::is_some).collect();
                    frame.next += 1;
                    tasks.push(PlaceTask::AfterParallel(frame));
                    tasks.push(PlaceTask::Enter(child, x, y));
                } else {
                    bottom = frame.bottom;
                }
            }
            PlaceTask::AfterParallel(mut frame) => {
                frame.bottom = frame.bottom.max(bottom);
                let actual_max_x = positions
                    .iter()
                    .enumerate()
                    .filter(|(idx, pos)| pos.is_some() && !frame.placed.get(*idx).copied().unwrap_or(false))
                    .filter_map(|(idx, pos)| pos.map(|pos| pos[0] + nodes[idx].width + nodes[idx].right))
                    .fold(f32::NEG_INFINITY, f32::max);
                if actual_max_x.is_finite() {
                    frame.x = frame.x.max(actual_max_x + H_GAP);
                }
                tasks.push(PlaceTask::Parallel(frame));
            }
            PlaceTask::RestoreBottom(previous) => bottom = previous,
        }
    }
}

pub fn auto_layout_filtered(
    project: &mut LoreCraftProject,
    heights: &HashMap<u64, f32>,
    hidden: &HashSet<u64>,
    reading_mode: bool,
    metrics: LayoutMetrics,
) {
    let nodes = layout_nodes(project, heights, hidden, reading_mode, metrics);
    let visible: Vec<_> = project.nodes.iter().map(|node| !hidden.contains(&node.id)).collect();
    let (roots, edges) = layout_forest(&nodes, &visible);
    // Measure the ownership forest so shared merges contribute only once.
    let widths = subtree_widths(&nodes, &edges);
    let mut positions = vec![None; nodes.len()];
    let mut x = 0.0;
    for root in roots {
        place(root, x, &nodes, &edges, &widths, &mut positions);
        x += widths[root] + H_GAP;
    }
    for (node, pos) in project.nodes.iter_mut().zip(positions) {
        if let Some(pos) = pos {
            node.pos = pos;
        }
    }
}

#[cfg(test)]
fn node_width(project: &LoreCraftProject, id: u64) -> f32 {
    project.node(id).map(card_width).unwrap_or(240.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const METRICS: LayoutMetrics = LayoutMetrics { wing_width: 176.0, wing_gap: 8.0 };
    use crate::graph::{LoreCraftProject, NodeKind, OutputPort};

    #[test]
    fn title_page_parallel_chapters_have_separate_vertical_spines() {
        let mut project = LoreCraftProject::new_empty("Acts");
        let title = project.nodes[0].id;
        project.nodes.truncate(1);
        project.nodes[0].outputs.clear();
        let first = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Act I").unwrap();
        auto_layout(&mut project, false, METRICS);
        let title_x = project.node(title).unwrap().pos[0];
        let second = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Act II").unwrap();
        let first_scene = project.add_typed_branch(first, NodeKind::Dialogue, 300.0, "Branch", "Line").unwrap();
        let second_scene = project.add_typed_branch(second, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        assert!(project.validate().is_empty());
        auto_layout(&mut project, false, METRICS);
        assert_eq!(project.node(title).unwrap().pos[0], title_x);
        let a = project.node(first).unwrap();
        let b = project.node(second).unwrap();
        let a_scene = project.node(first_scene).unwrap();
        let b_scene = project.node(second_scene).unwrap();
        assert!(a.pos[0] + card_width(a) < b.pos[0]);
        assert_eq!(a.pos[1], b.pos[1]);
        assert_eq!(a.pos[0] + card_width(a) * 0.5, a_scene.pos[0] + card_width(a_scene) * 0.5);
        assert_eq!(b.pos[0] + card_width(b) * 0.5, b_scene.pos[0] + card_width(b_scene) * 0.5);
        assert!(a_scene.pos[1] > a.pos[1] && b_scene.pos[1] > b.pos[1]);
    }

    #[test]
    fn title_page_two_parallel_children_are_laid_out_side_by_side() {
        let mut project = LoreCraftProject::new_empty("Acts");
        let title = project.nodes[0].id;
        let scene = project.nodes[1].id;
        let chapter = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Branch", "Act I").unwrap();
        assert!(project.validate().is_empty());
        auto_layout(&mut project, false, METRICS);
        let title_x = project.node(title).unwrap().pos[0];
        let scene_node = project.node(scene).unwrap();
        let chapter_node = project.node(chapter).unwrap();
        assert_eq!(project.node(title).unwrap().pos[0], title_x);
        assert_eq!(scene_node.pos[1], chapter_node.pos[1]);
        let (left, right) = if scene_node.pos[0] < chapter_node.pos[0] { (scene_node, chapter_node) } else { (chapter_node, scene_node) };
        assert!(left.pos[0] + card_width(left) < right.pos[0]);
    }

    #[test]
    fn parallel_columns_use_actual_right_edge_of_shifted_spine_subtree() {
        let mut project = LoreCraftProject::new_empty("Acts");
        let title = project.nodes[0].id;
        project.nodes[0].outputs.clear();
        let act_one = project.add_node(NodeKind::Chapter, "Act I", [0.0, 0.0]);
        let act_two = project.add_node(NodeKind::Chapter, "Act II", [0.0, 0.0]);
        project.node_mut(act_one).unwrap().width = 610.0;
        let scene = project.add_node(NodeKind::Scene, "Scene 1", [0.0, 0.0]);
        let notes: Vec<u64> = (0..3)
            .map(|i| {
                let title = format!("Note {i}");
                project.add_node(NodeKind::Comment, &title, [0.0, 0.0])
            })
            .collect();
        connect(&mut project, title, act_one);
        connect(&mut project, title, act_two);
        connect(&mut project, act_one, scene);
        for note in &notes {
            connect(&mut project, scene, *note);
        }
        auto_layout(&mut project, false, METRICS);
        let act_two_x = project.node(act_two).unwrap().pos[0];
        let mut max_right = f32::NEG_INFINITY;
        for id in std::iter::once(act_one).chain(std::iter::once(scene)).chain(notes.iter().copied()) {
            let node = project.node(id).unwrap();
            max_right = max_right.max(node.pos[0] + card_width(node));
        }
        assert!(max_right <= act_two_x, "first parallel column overlaps the second: {max_right} > {act_two_x}");
    }

    fn connect(project: &mut LoreCraftProject, from: u64, to: u64) {
        let id = project.alloc_id();
        project.node_mut(from).unwrap().outputs.push(OutputPort { id, label: String::new(), target: Some(to) });
    }

    #[test]
    fn chained_merge_diamonds_layout() {
        let mut project = LoreCraftProject::new_empty("test");
        let mut current = project.nodes[1].id;
        let mut diamonds = Vec::new();
        for _ in 0..25 {
            let choice = project.add_node(NodeKind::Choice, "Choice", [0.0, 0.0]);
            let left = project.add_node(NodeKind::Option, "Left", [0.0, 0.0]);
            let right = project.add_node(NodeKind::Option, "Right", [0.0, 0.0]);
            let merge = project.add_node(NodeKind::Scene, "Merge", [0.0, 0.0]);
            for (from, to) in [(current, choice), (choice, left), (choice, right), (left, merge), (right, merge)] {
                connect(&mut project, from, to);
            }
            diamonds.push((choice, left, right, merge));
            current = merge;
        }
        auto_layout(&mut project, false, METRICS);
        for (choice, left, right, merge) in diamonds {
            let choice = project.node(choice).unwrap().pos;
            let left = project.node(left).unwrap().pos;
            let right = project.node(right).unwrap().pos;
            let merge = project.node(merge).unwrap().pos;
            assert!(left[1] > choice[1] && right[1] > choice[1]);
            assert!(merge[1] >= left[1].max(right[1]) + DEFAULT_CARD_H);
            assert!(merge[0] > left[0].min(right[0]) - 1.0 && merge[0].abs() < 1_000_000.0);
        }
        for (i, node) in project.nodes.iter().enumerate() {
            for other in &project.nodes[i + 1..] {
                assert!(
                    node.pos[0] + card_width(node) <= other.pos[0]
                        || other.pos[0] + card_width(other) <= node.pos[0]
                        || (node.pos[1] - other.pos[1]).abs() >= DEFAULT_CARD_H
                );
            }
        }
    }

    #[test]
    fn long_linear_chain_layout() {
        let mut project = LoreCraftProject::new_empty("test");
        let mut previous = project.nodes[1].id;
        for _ in 2..500 {
            let next = project.add_node(NodeKind::Scene, "Scene", [0.0, 0.0]);
            connect(&mut project, previous, next);
            previous = next;
        }
        auto_layout(&mut project, false, METRICS);
        assert_eq!(project.nodes.len(), 500);
        for pair in project.nodes.windows(2) {
            assert_eq!(pair[0].pos[0], pair[1].pos[0]);
            assert!(pair[1].pos[1] >= pair[0].pos[1] + DEFAULT_CARD_H + V_GAP);
        }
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
        auto_layout(&mut project, false, METRICS);
        let parent_node = project.node(parent).unwrap();
        let scene_node = project.node(scene).unwrap();
        let center = |node: &crate::graph::GraphNode| node.pos[0] + node.width.clamp(160.0, 720.0) * 0.5;
        assert_eq!(center(parent_node), center(scene_node));
        assert!(scene_node.pos[1] > parent_node.pos[1]);
        assert!(project.node(quest).is_some());
    }

    #[test]
    fn comment_is_placed_horizontally_right_of_parent() {
        let mut project = LoreCraftProject::new_empty("Story");
        let parent = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let next = project.add_typed_branch(parent, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();
        let comment = project.add_typed_branch(parent, NodeKind::Comment, 300.0, "Branch", "Comment").unwrap();
        auto_layout(&mut project, false, METRICS);
        let parent_pos = project.node(parent).unwrap().pos;
        let parent_width = card_width(project.node(parent).unwrap());
        let comment_pos = project.node(comment).unwrap().pos;
        let next_pos = project.node(next).unwrap().pos;
        assert_eq!(comment_pos[1], parent_pos[1]);
        assert!(comment_pos[0] >= parent_pos[0] + parent_width + H_GAP);
        assert!(next_pos[1] > parent_pos[1]);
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
        auto_layout(&mut project, false, METRICS);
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
        auto_layout(&mut project, false, METRICS);
        let p1 = project.node(scene1).unwrap().pos;
        let p2 = project.node(scene2).unwrap().pos;
        let pe = project.node(end).unwrap().pos;
        let pq = project.node(quest).unwrap().pos;
        assert_eq!(p1[0], p2[0]);
        assert_eq!(p2[0], pe[0]);
        assert!(pq[0] > p1[0]);
    }

    #[test]
    fn side_branches_align_with_attached_row_and_clear_tall_material() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let side1 = project.add_node(NodeKind::Quest, "Side 1", [0.0, 0.0]);
        let side2 = project.add_node(NodeKind::Quest, "Side 2", [0.0, 0.0]);
        let material = project.add_node(NodeKind::Material, "Material", [0.0, 0.0]);
        let comment = project.add_node(NodeKind::Comment, "Comment", [0.0, 0.0]);
        connect(&mut project, scene, material);
        connect(&mut project, scene, comment);
        connect(&mut project, scene, side1);
        connect(&mut project, scene, side2);
        let mut heights = HashMap::new();
        heights.insert(material, 500.0);
        auto_layout_with_heights(&mut project, &heights, false, METRICS);
        let scene_node = project.node(scene).unwrap();
        let material_node = project.node(material).unwrap();
        let attached_x = scene_node.pos[0] + card_width(scene_node) + H_GAP;
        let side1_node = project.node(side1).unwrap();
        let side2_node = project.node(side2).unwrap();
        assert_eq!(material_node.pos[0], attached_x);
        assert_eq!(side1_node.pos[0], attached_x);
        assert_eq!(side2_node.pos[0], side1_node.pos[0] + card_width(side1_node) + H_GAP);
        let attached_bottom = (scene_node.pos[1] + DEFAULT_CARD_H).max(material_node.pos[1] + 500.0);
        assert_eq!(side1_node.pos[1], attached_bottom + 40.0);
        assert_eq!(side2_node.pos[1], attached_bottom + 40.0);
    }

    #[test]
    fn parent_subtree_width_uses_max_of_side_and_attached_rows() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let side = project.add_node(NodeKind::Quest, "Side", [0.0, 0.0]);
        let comment = project.add_node(NodeKind::Comment, "Comment", [0.0, 0.0]);
        connect(&mut project, scene, side);
        connect(&mut project, scene, comment);
        let next_root = project.add_node(NodeKind::Scene, "Disconnected root", [0.0, 0.0]);
        auto_layout(&mut project, false, METRICS);
        let scene_node = project.node(scene).unwrap();
        let side_node = project.node(side).unwrap();
        let comment_node = project.node(comment).unwrap();
        let next_node = project.node(next_root).unwrap();
        let side_right = side_node.pos[0] + card_width(side_node);
        let comment_right = comment_node.pos[0] + card_width(comment_node);
        assert_eq!(next_node.pos[0], side_right.max(comment_right) + H_GAP);
        assert!(next_node.pos[0] > scene_node.pos[0] + card_width(scene_node));
    }

    #[test]
    fn state_node_stays_on_the_main_spine() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let state = project.add_node(NodeKind::State, "state", [0.0, 0.0]);
        let end = project.add_node(NodeKind::End, "end", [0.0, 0.0]);
        connect(&mut project, scene, state);
        connect(&mut project, state, end);
        auto_layout(&mut project, false, METRICS);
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
        auto_layout(&mut project, false, METRICS);
        let expected_center = project.node(title_page).unwrap().pos[0] + 120.0;
        for id in [title_page, chapter, scene, state] {
            let node = project.node(id).unwrap();
            let width = node.width.clamp(160.0, 720.0).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 });
            assert_eq!(node.pos[0] + width * 0.5, expected_center);
        }
    }

    #[test]
    fn next_scene_stays_compact_beside_non_converging_side_subtree() {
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
        auto_layout(&mut project, false, METRICS);
        let p1 = project.node(scene1).unwrap().pos;
        let p2 = project.node(scene2).unwrap().pos;
        let p3 = project.node(scene3).unwrap().pos;
        let child_pos = project.node(child).unwrap().pos;
        assert_eq!(p1[0], 0.0);
        assert_eq!(p2[0], 0.0);
        assert_eq!(p3[0], 0.0);
        assert_eq!(p3[1], p2[1] + DEFAULT_CARD_H + V_GAP);
        assert!(child_pos[0] > p2[0] + node_width(&project, scene2));
    }

    #[test]
    fn spine_child_stays_compact_beside_tall_side_branches() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let comment = project.add_node(NodeKind::Comment, "Comment", [0.0, 0.0]);
        let quest = project.add_node(NodeKind::Quest, "Quest", [0.0, 0.0]);
        let quest_end = project.add_node(NodeKind::End, "Quest End", [0.0, 0.0]);
        let todo = project.add_node(NodeKind::Todo, "TODO", [0.0, 0.0]);
        let todo_end = project.add_node(NodeKind::End, "TODO End", [0.0, 0.0]);
        let next = project.add_node(NodeKind::Scene, "Next", [0.0, 0.0]);
        connect(&mut project, scene, comment);
        connect(&mut project, scene, quest);
        connect(&mut project, quest, quest_end);
        connect(&mut project, scene, todo);
        connect(&mut project, todo, todo_end);
        connect(&mut project, scene, next);
        let mut heights = HashMap::new();
        for id in [quest, quest_end, todo, todo_end] {
            heights.insert(id, 400.0);
        }
        auto_layout_with_heights(&mut project, &heights, false, METRICS);
        let scene_node = project.node(scene).unwrap();
        let comment_node = project.node(comment).unwrap();
        let quest_node = project.node(quest).unwrap();
        let todo_node = project.node(todo).unwrap();
        let next_node = project.node(next).unwrap();
        let attached_bottom = (scene_node.pos[1] + DEFAULT_CARD_H).max(comment_node.pos[1] + DEFAULT_CARD_H);
        let side_x = scene_node.pos[0] + card_width(scene_node) + H_GAP;
        assert_eq!(quest_node.pos[0], side_x);
        assert_eq!(quest_node.pos[1], attached_bottom + 40.0);
        assert_eq!(todo_node.pos[0], side_x + card_width(quest_node) + H_GAP);
        assert_eq!(todo_node.pos[1], attached_bottom + 40.0);
        assert!(quest_node.pos[0] > scene_node.pos[0] + card_width(scene_node));
        assert!(todo_node.pos[0] > scene_node.pos[0] + card_width(scene_node));
        assert_eq!(next_node.pos[1], attached_bottom + V_GAP);
        let boxes: Vec<(&crate::graph::GraphNode, f32, f32)> = [scene, comment, quest, quest_end, todo, todo_end, next]
            .into_iter()
            .map(|id| {
                let node = project.node(id).unwrap();
                let height = heights.get(&id).copied().unwrap_or(DEFAULT_CARD_H).max(DEFAULT_CARD_H);
                (node, card_width(node), height)
            })
            .collect();
        for i in 0..boxes.len() {
            for j in i + 1..boxes.len() {
                let (a, aw, ah) = boxes[i];
                let (b, bw, bh) = boxes[j];
                let overlaps = a.pos[0] < b.pos[0] + bw && b.pos[0] < a.pos[0] + aw && a.pos[1] < b.pos[1] + bh && b.pos[1] < a.pos[1] + ah;
                assert!(!overlaps, "nodes {} and {} overlap", a.title, b.title);
            }
        }
    }

    #[test]
    fn converging_option_branch_keeps_merge_target_below_both_predecessors() {
        let mut project = LoreCraftProject::new_empty("test");
        let choice = project.add_node(NodeKind::Choice, "Choice", [0.0, 0.0]);
        let left = project.add_node(NodeKind::Option, "Left", [0.0, 0.0]);
        let right = project.add_node(NodeKind::Option, "Right", [0.0, 0.0]);
        let merge = project.add_node(NodeKind::Scene, "Merge", [0.0, 0.0]);
        connect(&mut project, choice, left);
        connect(&mut project, choice, right);
        connect(&mut project, left, merge);
        connect(&mut project, right, merge);
        let mut heights = HashMap::new();
        heights.insert(right, 400.0);
        auto_layout_with_heights(&mut project, &heights, false, METRICS);
        let choice_node = project.node(choice).unwrap();
        let left_node = project.node(left).unwrap();
        let right_node = project.node(right).unwrap();
        let merge_node = project.node(merge).unwrap();
        assert_eq!(left_node.pos[1], choice_node.pos[1] + DEFAULT_CARD_H + V_GAP);
        assert_eq!(right_node.pos[1], choice_node.pos[1] + DEFAULT_CARD_H + 40.0);
        assert!(merge_node.pos[1] >= left_node.pos[1] + DEFAULT_CARD_H);
        assert!(merge_node.pos[1] >= right_node.pos[1] + 400.0);
    }

    #[test]
    fn spine_child_starts_below_tall_attached_material() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();
        let chapter = project.add_typed_branch(scene, NodeKind::Chapter, 300.0, "Branch", "Chapter").unwrap();
        let child_scene = project.add_typed_branch(chapter, NodeKind::Scene, 300.0, "Branch", "Scene").unwrap();

        let mut heights = HashMap::new();
        heights.insert(material, 500.0);
        auto_layout_with_heights(&mut project, &heights, false, METRICS);

        let scene_node = project.node(scene).unwrap();
        let material_node = project.node(material).unwrap();
        let chapter_node = project.node(chapter).unwrap();
        let attached_bottom = (scene_node.pos[1] + DEFAULT_CARD_H).max(material_node.pos[1] + 500.0);
        assert!(material_node.pos[1] + 500.0 > scene_node.pos[1] + DEFAULT_CARD_H);
        assert_eq!(chapter_node.pos[1], attached_bottom + V_GAP);
        assert!(project.node(child_scene).unwrap().pos[1] > chapter_node.pos[1]);
    }

    #[test]
    fn spine_child_stays_compact_when_attached_cards_are_short() {
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let comment = project.add_typed_branch(scene, NodeKind::Comment, 300.0, "Branch", "Comment").unwrap();
        let next = project.add_typed_branch(scene, NodeKind::Scene, 300.0, "Branch", "Next").unwrap();
        let mut heights = HashMap::new();
        heights.insert(comment, 40.0);
        auto_layout_with_heights(&mut project, &heights, false, METRICS);
        let scene_node = project.node(scene).unwrap();
        let next_node = project.node(next).unwrap();
        assert_eq!(next_node.pos[1], scene_node.pos[1] + DEFAULT_CARD_H + V_GAP);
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
        auto_layout(&mut project, false, METRICS);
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
