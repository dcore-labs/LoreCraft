use crate::graph::{LoreCraftProject, NodeKind};
use std::collections::HashSet;

pub const MAX_PLAYTEST_STEPS: usize = 10_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpError {
    MissingNode,
    MissingTarget,
    Cycle,
    StepLimit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlaytestPosition {
    pub node_id: u64,
}

impl PlaytestPosition {
    pub fn at(node_id: u64) -> Self {
        Self { node_id }
    }

    /// Follow the selected outgoing target directly; a dialogue node is one complete beat.
    pub fn advance(self, project: &LoreCraftProject, target: Option<u64>, max_steps: usize) -> Result<Option<Self>, JumpError> {
        target.map(|id| resolve_playtest_target(project, id, max_steps).map(Self::at)).transpose()
    }
}

/// Follow consecutive jumps until a displayable node is reached.
pub fn resolve_playtest_target(project: &LoreCraftProject, start: u64, max_steps: usize) -> Result<u64, JumpError> {
    let mut current = start;
    let mut visited = HashSet::new();
    loop {
        let node = project.node(current).ok_or(JumpError::MissingNode)?;
        if node.kind != NodeKind::Jump {
            return Ok(current);
        }
        if !visited.insert(current) {
            return Err(JumpError::Cycle);
        }
        if visited.len() > max_steps {
            return Err(JumpError::StepLimit);
        }
        current = node.redirect_target.ok_or(JumpError::MissingTarget)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::DialogueLine;

    #[test]
    fn dialogue_beat_advances_directly_without_line_steps() {
        let mut project = LoreCraftProject::new_empty("Story");
        let next = project.nodes[1].id;
        let dialogue = project.add_node(NodeKind::Dialogue, "Conversation", [0.0, 0.0]);
        project.node_mut(dialogue).unwrap().dialogue_lines =
            ["First", "Second", "Third"].into_iter().map(|text| DialogueLine { speaker_id: None, text: text.into() }).collect();
        let beat = PlaytestPosition::at(dialogue);
        assert_eq!(beat.advance(&project, Some(next), 10).unwrap(), Some(PlaytestPosition::at(next)));
        assert_eq!(beat.advance(&project, None, 10).unwrap(), None);
    }

    #[test]
    fn jumps_resolve_and_stop_on_cycles_or_limits() {
        let mut project = LoreCraftProject::new_empty("Story");
        let scene = project.nodes[1].id;
        let first = project.add_node(NodeKind::Jump, "First", [0.0, 0.0]);
        let second = project.add_node(NodeKind::Jump, "Second", [0.0, 0.0]);
        project.node_mut(first).unwrap().redirect_target = Some(second);
        project.node_mut(second).unwrap().redirect_target = Some(scene);
        assert_eq!(resolve_playtest_target(&project, first, 2), Ok(scene));
        assert_eq!(resolve_playtest_target(&project, first, 1), Err(JumpError::StepLimit));
        project.node_mut(second).unwrap().redirect_target = Some(first);
        assert_eq!(resolve_playtest_target(&project, first, 10), Err(JumpError::Cycle));
        project.node_mut(second).unwrap().redirect_target = None;
        assert_eq!(resolve_playtest_target(&project, first, 10), Err(JumpError::MissingTarget));
        project.node_mut(second).unwrap().redirect_target = Some(u64::MAX);
        assert_eq!(resolve_playtest_target(&project, first, 10), Err(JumpError::MissingNode));
    }
}
