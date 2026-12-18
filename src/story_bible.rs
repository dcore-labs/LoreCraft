use crate::app::{LeftTab, LoreCraftApp};
use crate::graph::{LoreCraftProject, NodeKind};
use crate::i18n::t;
use eframe::egui;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BibleTab {
    All,
    Lore,
    References,
    Locations,
    Todo,
    Characters,
}

impl BibleTab {
    const ALL: [Self; 6] = [Self::All, Self::Lore, Self::References, Self::Locations, Self::Todo, Self::Characters];

    fn label_key(self) -> &'static str {
        match self {
            Self::All => "bible.tab_all",
            Self::Lore => "bible.tab_lore",
            Self::References => "bible.tab_references",
            Self::Locations => "bible.tab_locations",
            Self::Todo => "bible.tab_todo",
            Self::Characters => "bible.tab_characters",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BibleEntry {
    pub tab: BibleTab,
    pub title: String,
    pub snippet: String,
    pub node_id: Option<u64>,
    pub character_id: Option<u64>,
}

pub fn build_entries(project: &LoreCraftProject, tab: BibleTab, query: &str) -> Vec<BibleEntry> {
    let mut entries = Vec::new();
    if matches!(tab, BibleTab::All | BibleTab::Lore) {
        for node in &project.nodes {
            if let Some(note) = node.lore_note.as_deref().filter(|note| !note.trim().is_empty()) {
                entries.push(BibleEntry {
                    tab: BibleTab::Lore,
                    title: node.title.clone(),
                    snippet: note.to_string(),
                    node_id: Some(node.id),
                    character_id: None,
                });
            }
        }
    }
    if matches!(tab, BibleTab::All | BibleTab::References) {
        for node in &project.nodes {
            if let Some(note) = node.reference_note.as_deref().filter(|note| !note.trim().is_empty()) {
                entries.push(BibleEntry {
                    tab: BibleTab::References,
                    title: node.title.clone(),
                    snippet: note.to_string(),
                    node_id: Some(node.id),
                    character_id: None,
                });
            }
        }
    }
    if matches!(tab, BibleTab::All | BibleTab::Locations) {
        for node in &project.nodes {
            if !node.location.trim().is_empty() {
                entries.push(BibleEntry {
                    tab: BibleTab::Locations,
                    title: node.title.clone(),
                    snippet: node.location.clone(),
                    node_id: Some(node.id),
                    character_id: None,
                });
            }
        }
    }
    if matches!(tab, BibleTab::All | BibleTab::Todo) {
        for node in project.nodes.iter().filter(|node| node.kind == NodeKind::Todo) {
            entries.push(BibleEntry {
                tab: BibleTab::Todo,
                title: node.title.clone(),
                snippet: node.content.clone(),
                node_id: Some(node.id),
                character_id: None,
            });
        }
    }
    if matches!(tab, BibleTab::All | BibleTab::Characters) {
        for character in &project.characters {
            let state_count = project
                .nodes
                .iter()
                .filter(|node| node.kind == NodeKind::State)
                .flat_map(|node| &node.state_changes)
                .filter(|change| change.character_id == character.id)
                .count();
            let snippet = format!("{} / {} · {}", character.role, character.age, state_count);
            entries.push(BibleEntry {
                tab: BibleTab::Characters,
                title: character.name.clone(),
                snippet,
                node_id: None,
                character_id: Some(character.id),
            });
        }
    }
    let query = query.trim().to_lowercase();
    if !query.is_empty() {
        entries.retain(|entry| entry.title.to_lowercase().contains(&query) || entry.snippet.to_lowercase().contains(&query));
    }
    entries
}

pub fn show(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.show_story_bible {
        return;
    }
    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        app.show_story_bible = false;
        return;
    }
    let entries = build_entries(&app.project, app.bible_tab, &app.bible_query);
    let mut open = app.show_story_bible;
    egui::Window::new(t(app.lang, "bible.title"))
        .id(egui::Id::new("story_bible_window"))
        .fixed_size(egui::vec2(480.0, 440.0))
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .order(egui::Order::Foreground)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add(
                    egui::TextEdit::singleline(&mut app.bible_query)
                        .id(egui::Id::new("story_bible_search"))
                        .hint_text(t(app.lang, "bible.search"))
                        .desired_width(ui.available_width() - 28.0),
                );
                if ui.small_button("×").clicked() {
                    app.bible_query.clear();
                }
            });
            ui.horizontal(|ui| {
                for tab in BibleTab::ALL {
                    if ui.selectable_label(app.bible_tab == tab, t(app.lang, tab.label_key())).clicked() {
                        app.bible_tab = tab;
                    }
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if entries.is_empty() {
                    ui.label(t(app.lang, "bible.empty"));
                }
                for entry in &entries {
                    let width = ui.available_width();
                    let response = ui
                        .allocate_ui_with_layout(egui::vec2(width, 36.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                            let title = ui.add_sized(
                                [width, 18.0],
                                egui::Label::new(egui::RichText::new(&entry.title).strong()).truncate().sense(egui::Sense::click()),
                            );
                            ui.add_sized([width, 18.0], egui::Label::new(&entry.snippet).truncate());
                            title
                        })
                        .inner;
                    if response.clicked() {
                        if let Some(id) = entry.node_id {
                            app.select_and_center(id);
                            app.left_tab = LeftTab::Tree;
                        } else if let Some(id) = entry.character_id {
                            app.left_tab = LeftTab::Characters;
                            app.selected_character = Some(id);
                        }
                    }
                    ui.separator();
                }
            });
        });
    app.show_story_bible = open;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::characters::{Character, StateChange, StateOp};

    fn character(id: u64) -> Character {
        Character { id, name: "Mira".into(), role: "Hero".into(), age: "30".into(), color: [0; 3], vars: Vec::new(), icon: None, icon_hidden: false }
    }

    #[test]
    fn builds_each_section_and_combines_them() {
        let mut project = LoreCraftProject::new_empty("Start");
        let mut node = project.nodes[0].clone();
        node.lore_note = Some("Old legend".into());
        node.reference_note = Some("Book source".into());
        node.location = "North Keep".into();
        project.nodes[0] = node;
        let scene_id = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).map(|node| node.id).unwrap_or(1);
        if let Some(todo) = project.add_typed_branch(scene_id, NodeKind::Todo, 0.0, "Task", "TODO") {
            if let Some(todo_node) = project.node_mut(todo) {
                todo_node.content = "Find the key".into();
            }
        }
        project.characters.push(character(7));
        if let Some(state) = project.add_typed_branch(scene_id, NodeKind::State, 0.0, "State", "State") {
            if let Some(state_node) = project.node_mut(state) {
                state_node.state_changes.push(StateChange { character_id: 7, key: "mood".into(), op: StateOp::Set, value: "calm".into() });
            }
        }

        for (tab, expected) in
            [(BibleTab::Lore, 1), (BibleTab::References, 1), (BibleTab::Locations, 1), (BibleTab::Todo, 1), (BibleTab::Characters, 1)]
        {
            assert_eq!(build_entries(&project, tab, "").len(), expected);
        }
        let all = build_entries(&project, BibleTab::All, "");
        assert_eq!(all.len(), 5);
        assert!(all.iter().any(|entry| entry.tab == BibleTab::Characters && entry.snippet == "Hero / 30 · 1"));
    }

    #[test]
    fn filters_title_and_snippet_case_insensitively() {
        let mut project = LoreCraftProject::new_empty("Start");
        let node = &mut project.nodes[0];
        node.lore_note = Some("Ancient moon".into());
        assert_eq!(build_entries(&project, BibleTab::Lore, "START").len(), 1);
        assert_eq!(build_entries(&project, BibleTab::Lore, "MOON").len(), 1);
        assert!(build_entries(&project, BibleTab::Lore, "missing").is_empty());
    }
}
