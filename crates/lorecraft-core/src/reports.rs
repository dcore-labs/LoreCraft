use crate::graph::{Diagnostic, DiagnosticKind, LoreCraftProject, NodeKind};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug, Serialize)]
pub struct ProjectStats {
    pub nodes_by_kind: BTreeMap<NodeKind, usize>,
    pub word_count: usize,
    pub character_count: usize,
    pub chapter_count: usize,
}

impl ProjectStats {
    /// Count words in node content and characters in the project character list.
    pub fn from_project(project: &LoreCraftProject) -> Self {
        let mut nodes_by_kind: BTreeMap<_, _> = NodeKind::ALL.into_iter().map(|kind| (kind, 0)).collect();
        for node in &project.nodes {
            *nodes_by_kind.entry(node.kind).or_default() += 1;
        }
        Self {
            nodes_by_kind,
            word_count: project.nodes.iter().map(|node| node.story_text().split_whitespace().count()).sum(),
            character_count: project.characters.len(),
            chapter_count: project.nodes.iter().filter(|node| node.kind == NodeKind::Chapter).count(),
        }
    }

    pub fn to_json(&self) -> Result<String, String> {
        serde_json::to_string_pretty(self).map_err(|error| format!("Stats serialization failed: {error}"))
    }
}

#[derive(Serialize)]
struct ValidationReport<'a> {
    valid: bool,
    diagnostics: &'a [Diagnostic],
}

pub fn validation_json(diagnostics: &[Diagnostic]) -> Result<String, String> {
    serde_json::to_string_pretty(&ValidationReport { valid: diagnostics.is_empty(), diagnostics })
        .map_err(|error| format!("Validation serialization failed: {error}"))
}

impl fmt::Display for Diagnostic {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = match self.kind {
            DiagnosticKind::DuplicateNodeId => "Duplicate node ID",
            DiagnosticKind::DanglingRedirect => "Redirect points to a missing node",
            DiagnosticKind::InvalidCharacterReference => "State change references a missing character",
            DiagnosticKind::MissingTitlePage => "Project has no title page",
            DiagnosticKind::MultipleTitlePages => "Project has multiple title pages",
            DiagnosticKind::DanglingPort => "Output port has no valid target",
            DiagnosticKind::NextIdUnderflow => "Next graph ID is too low",
            DiagnosticKind::NextCharacterIdUnderflow => "Next character ID is too low",
            DiagnosticKind::InvalidSpeaker => "Dialogue references a missing speaker",
            DiagnosticKind::MissingJumpTarget => "Jump has no target",
            DiagnosticKind::DanglingJumpTarget => "Jump points to a missing node",
            DiagnosticKind::JumpHasOutputs => "Jump has outgoing ports",
            DiagnosticKind::OrphanedNode => "Node has no incoming connection after deletion",
        };
        write!(formatter, "{message}")?;
        if let Some(id) = self.node_id {
            write!(formatter, " (node {id})")?;
        }
        if let Some(id) = self.related_id {
            write!(formatter, " (related ID {id})")?;
        }
        Ok(())
    }
}
