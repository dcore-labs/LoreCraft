//! Pure-text screenplay helpers for the upcoming Script mode.

/// A Final Draft-style script element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScriptElement {
    SceneHeading,
    Action,
    Character,
    Parenthetical,
    Dialogue,
    Transition,
}

/// Returns the element created after pressing Enter on `el`.
pub fn next_element_on_enter(el: ScriptElement) -> ScriptElement {
    match el {
        ScriptElement::SceneHeading => ScriptElement::Action,
        ScriptElement::Action => ScriptElement::Action,
        ScriptElement::Character => ScriptElement::Dialogue,
        ScriptElement::Parenthetical => ScriptElement::Dialogue,
        ScriptElement::Dialogue => ScriptElement::Action,
        ScriptElement::Transition => ScriptElement::SceneHeading,
    }
}

/// Cycles through elements while pressing Tab on `el`.
pub fn cycle_element_on_tab(el: ScriptElement) -> ScriptElement {
    match el {
        ScriptElement::Action => ScriptElement::Character,
        ScriptElement::Character => ScriptElement::Transition,
        ScriptElement::Transition => ScriptElement::SceneHeading,
        ScriptElement::SceneHeading => ScriptElement::Action,
        ScriptElement::Dialogue => ScriptElement::Parenthetical,
        ScriptElement::Parenthetical => ScriptElement::Dialogue,
    }
}

const CHARACTER_MAX_CHARS: usize = 40;

fn is_scene_heading(upper: &str) -> bool {
    upper.starts_with("INT.")
        || upper.starts_with("EXT.")
        || upper.starts_with("INT./EXT.")
        || upper.starts_with("INT/EXT.")
        || upper.starts_with("I/E.")
}

fn is_transition(upper: &str) -> bool {
    upper.ends_with("TO:") || upper == "FADE OUT." || upper == "FADE IN:"
}

fn is_short_all_caps(line: &str) -> bool {
    line.chars().count() <= CHARACTER_MAX_CHARS && line.chars().any(|c| c.is_alphabetic()) && !line.chars().any(|c| c.is_lowercase())
}

fn is_contextual_element(prev: Option<ScriptElement>) -> bool {
    matches!(prev, Some(ScriptElement::Character | ScriptElement::Dialogue | ScriptElement::Parenthetical))
}

/// Classifies a single script line using Fountain / Final Draft heuristics.
pub fn classify_line(line: &str, prev: Option<ScriptElement>) -> ScriptElement {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return ScriptElement::Action;
    }
    // Fountain forced scene heading: Lines starting with a single dot '.' followed by non-dot text
    // e.g. .THE GLOBE THEATRE classify as SceneHeading
    if trimmed.starts_with('.') && !trimmed.starts_with("..") {
        return ScriptElement::SceneHeading;
    }
    // Lines starting with '#' (Fountain section header, e.g. # ACT I) do NOT classify as Character
    if trimmed.starts_with('#') {
        // '#' prefixed lines are section headers, not character cues
        let upper = trimmed.to_uppercase();
        if is_scene_heading(&upper) {
            return ScriptElement::SceneHeading;
        }
        if is_transition(&upper) {
            return ScriptElement::Transition;
        }
        // If it doesn't match scene heading or transition, treat as Action
        return ScriptElement::Action;
    }
    let upper = trimmed.to_uppercase();
    if is_scene_heading(&upper) {
        return ScriptElement::SceneHeading;
    }
    if is_transition(&upper) {
        return ScriptElement::Transition;
    }
    if trimmed.starts_with('(') && is_contextual_element(prev) {
        return ScriptElement::Parenthetical;
    }
    if is_short_all_caps(trimmed) {
        return ScriptElement::Character;
    }
    if is_contextual_element(prev) {
        return ScriptElement::Dialogue;
    }
    ScriptElement::Action
}

/// A structural script validation failure with a 1-based line number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptValidationError {
    pub line: usize,
    pub message: String,
}

impl std::fmt::Display for ScriptValidationError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ScriptValidationError {}

/// Checks obvious structural issues in script text.
pub fn validate_script_text(text: &str) -> Result<(), ScriptValidationError> {
    let mut prev = None;
    for (index, raw) in text.lines().enumerate() {
        let line_no = index + 1;
        let trimmed = raw.trim();
        if trimmed.is_empty() {
            continue;
        }
        if trimmed.starts_with('(') {
            if !is_contextual_element(prev) {
                return Err(ScriptValidationError {
                    line: line_no,
                    message: "parenthetical must follow character, dialogue, or parenthetical".to_string(),
                });
            }
            if !trimmed.contains(')') {
                return Err(ScriptValidationError { line: line_no, message: "unclosed parenthetical".to_string() });
            }
        }
        prev = Some(classify_line(trimmed, prev));
    }
    Ok(())
}

/// Estimates US Letter page count at roughly 55 lines per page.
pub fn estimate_page_count(text: &str) -> usize {
    text.lines().count().div_ceil(55)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::LoreCraftProject;

    #[test]
    fn next_element_follows_final_draft_defaults() {
        assert_eq!(next_element_on_enter(ScriptElement::SceneHeading), ScriptElement::Action);
        assert_eq!(next_element_on_enter(ScriptElement::Action), ScriptElement::Action);
        assert_eq!(next_element_on_enter(ScriptElement::Character), ScriptElement::Dialogue);
        assert_eq!(next_element_on_enter(ScriptElement::Parenthetical), ScriptElement::Dialogue);
        assert_eq!(next_element_on_enter(ScriptElement::Dialogue), ScriptElement::Action);
        assert_eq!(next_element_on_enter(ScriptElement::Transition), ScriptElement::SceneHeading);
    }

    #[test]
    fn tab_cycling_matches_final_draft_feel() {
        assert_eq!(cycle_element_on_tab(ScriptElement::Action), ScriptElement::Character);
        assert_eq!(cycle_element_on_tab(ScriptElement::Character), ScriptElement::Transition);
        assert_eq!(cycle_element_on_tab(ScriptElement::Transition), ScriptElement::SceneHeading);
        assert_eq!(cycle_element_on_tab(ScriptElement::SceneHeading), ScriptElement::Action);
        assert_eq!(cycle_element_on_tab(ScriptElement::Dialogue), ScriptElement::Parenthetical);
        assert_eq!(cycle_element_on_tab(ScriptElement::Parenthetical), ScriptElement::Dialogue);
    }

    #[test]
    fn fountain_dot_scene_heading_classifies_as_scene_heading() {
        assert_eq!(classify_line(".THE GLOBE THEATRE", None), ScriptElement::SceneHeading);
        assert_eq!(classify_line(".FADE IN.", None), ScriptElement::SceneHeading);
    }

    #[test]
    fn fountain_section_header_does_not_classify_as_character() {
        // Lines starting with '#' do NOT classify as Character
        // They classify as SceneHeading if they match heading patterns, otherwise Action
        assert_ne!(classify_line("# ACT I", None), ScriptElement::Character);
        assert_ne!(classify_line("# SCENE 1", None), ScriptElement::Character);
    }

    #[test]
    fn classify_line_recognizes_standard_elements() {
        assert_eq!(classify_line("INT. HOUSE - DAY", None), ScriptElement::SceneHeading);
        assert_eq!(classify_line("ext. park - night", None), ScriptElement::SceneHeading);
        assert_eq!(classify_line("CUT TO:", None), ScriptElement::Transition);
        assert_eq!(classify_line("FADE OUT.", None), ScriptElement::Transition);
        assert_eq!(classify_line("FADE IN:", None), ScriptElement::Transition);
        assert_eq!(classify_line("(beat)", Some(ScriptElement::Character)), ScriptElement::Parenthetical);
        assert_eq!(classify_line("ALICE", None), ScriptElement::Character);
        assert_eq!(classify_line("Hello there.", Some(ScriptElement::Character)), ScriptElement::Dialogue);
        assert_eq!(classify_line("She runs away.", None), ScriptElement::Action);
        assert_eq!(classify_line("   ", None), ScriptElement::Action);
        assert_eq!(classify_line("A VERY LONG ALL CAPS LINE THAT SHOULD NOT BE TREATED AS A CHARACTER CUE", None), ScriptElement::Action);
    }

    #[test]
    fn validate_script_text_accepts_valid_script() {
        let text = "INT. ROOM - DAY\n\nALICE\n(beat)\nHello there.\n\nCUT TO:";
        assert_eq!(validate_script_text(text), Ok(()));
    }

    #[test]
    fn validate_script_text_reports_line_numbers() {
        let orphaned = "INT. ROOM - DAY\nShe looks around.\n(beat)\n";
        let error = validate_script_text(orphaned).unwrap_err();
        assert_eq!(error.line, 3);

        let unclosed = "INT. ROOM - DAY\nALICE\n(beat\nHello.\n";
        let error = validate_script_text(unclosed).unwrap_err();
        assert_eq!(error.line, 3);
        assert!(error.message.contains("unclosed"));
    }

    #[test]
    fn estimate_page_count_uses_55_lines_per_page() {
        assert_eq!(estimate_page_count(""), 0);
        assert_eq!(estimate_page_count("One line"), 1);
        assert_eq!(estimate_page_count(&vec!["line"; 55].join("\n")), 1);
        assert_eq!(estimate_page_count(&vec!["line"; 56].join("\n")), 2);
        assert_eq!(estimate_page_count(&vec!["line"; 110].join("\n")), 2);
    }

    #[test]
    fn script_text_serde_roundtrip() {
        let mut project = LoreCraftProject::new_empty("Script");
        assert_eq!(project.script_text, None);
        let json = serde_json::to_string(&project).unwrap();
        assert!(!json.contains("script_text"));
        let decoded: LoreCraftProject = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, project);

        project.script_text = Some("INT. ROOM - DAY\n\nALICE\nHello.".to_string());
        let json = serde_json::to_string(&project).unwrap();
        assert!(json.contains("script_text"));
        let decoded: LoreCraftProject = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded, project);
        assert_eq!(decoded.script_text, project.script_text);
    }

    #[test]
    fn missing_script_text_defaults_to_none() {
        let legacy: LoreCraftProject = serde_json::from_str(r#"{"version":2,"project_name":"Legacy"}"#).unwrap();
        assert_eq!(legacy.script_text, None);
    }
}
