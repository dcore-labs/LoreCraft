use crate::graph::LoreCraftProject;
use std::collections::{HashMap, HashSet};

const CARD_W: f32 = 240.0;
const H_GAP: f32 = 48.0;
const V_GAP: f32 = 64.0;
const DEFAULT_CARD_H: f32 = 130.0;

/// Arrange graph components from left to right, preserving output order.
pub fn auto_layout(project: &mut LoreCraftProject) {
    auto_layout_with_heights(project, &HashMap::new());
}

pub fn auto_layout_with_heights(project: &mut LoreCraftProject, heights: &HashMap<u64, f32>) {
    let ids: HashSet<u64> = project.nodes.iter().map(|node| node.id).collect();
    let mut incoming = HashSet::new();
    for node in &project.nodes {
        for output in &node.outputs {
            if let Some(target) = output.target.filter(|id| ids.contains(id)) {
                incoming.insert(target);
            }
        }
    }

    let mut positions = HashMap::new();
    let mut visited = HashSet::new();
    let mut x = 0.0;
    let roots: Vec<u64> = project
        .nodes
        .iter()
        .map(|n| n.id)
        .filter(|id| !incoming.contains(id))
        .collect();
    for id in roots.into_iter().chain(project.nodes.iter().map(|n| n.id)) {
        if visited.contains(&id) {
            continue;
        }
        let width = subtree_width(id, project, &ids, &mut HashSet::new());
        place(
            id,
            x,
            0.0,
            project,
            &ids,
            heights,
            &mut visited,
            &mut positions,
        );
        x += width + H_GAP;
    }
    for node in &mut project.nodes {
        if let Some(pos) = positions.get(&node.id) {
            node.pos = *pos;
        }
    }
}

fn children(id: u64, project: &LoreCraftProject, ids: &HashSet<u64>) -> Vec<u64> {
    project
        .node(id)
        .into_iter()
        .flat_map(|n| n.outputs.iter())
        .filter_map(|p| p.target.filter(|target| ids.contains(target)))
        .collect()
}

fn subtree_width(
    id: u64,
    project: &LoreCraftProject,
    ids: &HashSet<u64>,
    path: &mut HashSet<u64>,
) -> f32 {
    if !path.insert(id) {
        return CARD_W;
    }
    let widths: Vec<f32> = children(id, project, ids)
        .into_iter()
        .map(|child| subtree_width(child, project, ids, path))
        .collect();
    path.remove(&id);
    if widths.is_empty() {
        CARD_W
    } else {
        widths.iter().sum::<f32>() + H_GAP * (widths.len() - 1) as f32
    }
    .max(CARD_W)
}

fn place(
    id: u64,
    left: f32,
    y: f32,
    project: &LoreCraftProject,
    ids: &HashSet<u64>,
    heights: &HashMap<u64, f32>,
    visited: &mut HashSet<u64>,
    positions: &mut HashMap<u64, [f32; 2]>,
) -> f32 {
    if !visited.insert(id) {
        return CARD_W;
    }
    let kids = children(id, project, ids);
    let widths: Vec<f32> = kids
        .iter()
        .map(|child| subtree_width(*child, project, ids, &mut HashSet::new()))
        .collect();
    let children_span = widths.iter().sum::<f32>() + H_GAP * widths.len().saturating_sub(1) as f32;
    let span = CARD_W.max(children_span);
    positions.insert(id, [left + (span - CARD_W) * 0.5, y]);
    let mut child_x = left;
    for (child, width) in kids.into_iter().zip(widths) {
        let child_y = y
            + heights
                .get(&id)
                .copied()
                .unwrap_or(DEFAULT_CARD_H)
                .max(DEFAULT_CARD_H)
            + V_GAP;
        place(
            child, child_x, child_y, project, ids, heights, visited, positions,
        );
        child_x += width + H_GAP;
    }
    span
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{LoreCraftProject, NodeKind};

    #[test]
    fn branching_cycle_layout_does_not_overlap_or_panic() {
        let mut project = LoreCraftProject::new_empty("test");
        let root = project.nodes[0].id;
        let left = project.add_node(NodeKind::Scene, "left", [0.0, 0.0]);
        let right = project.add_node(NodeKind::Scene, "right", [0.0, 0.0]);
        let leaf = project.add_node(NodeKind::Scene, "leaf", [0.0, 0.0]);
        let p1 = project.alloc_id();
        let p2 = project.alloc_id();
        project.node_mut(root).unwrap().outputs.extend([
            crate::graph::OutputPort {
                id: p1,
                label: "1".into(),
                target: Some(left),
            },
            crate::graph::OutputPort {
                id: p2,
                label: "2".into(),
                target: Some(right),
            },
        ]);
        let p3 = project.alloc_id();
        project
            .node_mut(left)
            .unwrap()
            .outputs
            .push(crate::graph::OutputPort {
                id: p3,
                label: "next".into(),
                target: Some(leaf),
            });
        let p4 = project.alloc_id();
        project
            .node_mut(leaf)
            .unwrap()
            .outputs
            .push(crate::graph::OutputPort {
                id: p4,
                label: "cycle".into(),
                target: Some(root),
            });
        auto_layout(&mut project);
        for i in 0..project.nodes.len() {
            for other in &project.nodes[i + 1..] {
                let a = project.nodes[i].pos;
                let b = other.pos;
                assert!(
                    a[0] + CARD_W <= b[0]
                        || b[0] + CARD_W <= a[0]
                        || (a[1] - b[1]).abs() >= DEFAULT_CARD_H + V_GAP
                );
            }
        }
    }

    #[test]
    fn new_project_layout_positions_are_finite_and_reasonable() {
        let mut project = LoreCraftProject::new_empty("new project");
        auto_layout(&mut project);

        assert!(!project.nodes.is_empty());
        for node in &project.nodes {
            assert!(node.pos[0].is_finite() && node.pos[1].is_finite());
            assert!(node.pos[0].abs() < 10_000.0 && node.pos[1].abs() < 10_000.0);
        }
    }
}
