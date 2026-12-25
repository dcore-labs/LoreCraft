use crate::app::{LeftTab, LoreCraftApp};
use crate::graph::{LoreCraftProject, NodeKind, VariableKind};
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
    Comments,
    Materials,
    Drawings,
    Variables,
}

impl BibleTab {
    const ALL: [Self; 10] = [
        Self::All,
        Self::Lore,
        Self::References,
        Self::Locations,
        Self::Todo,
        Self::Characters,
        Self::Comments,
        Self::Materials,
        Self::Drawings,
        Self::Variables,
    ];

    fn label_key(self) -> &'static str {
        match self {
            Self::All => "bible.tab_all",
            Self::Lore => "bible.tab_lore",
            Self::References => "bible.tab_references",
            Self::Locations => "bible.tab_locations",
            Self::Todo => "bible.tab_todo",
            Self::Characters => "bible.tab_characters",
            Self::Comments => "bible.tab_comments",
            Self::Materials => "bible.tab_materials",
            Self::Drawings => "bible.tab_drawings",
            Self::Variables => "bible.tab_variables",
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
    pub comment_author: Option<String>,
    pub comment_created_at: Option<String>,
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
                    comment_author: None,
                    comment_created_at: None,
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
                    comment_author: None,
                    comment_created_at: None,
                });
            }
        }
    }
    if matches!(tab, BibleTab::All | BibleTab::Comments) {
        for node in project.nodes.iter().filter(|node| node.kind == NodeKind::Comment) {
            entries.push(BibleEntry {
                tab: BibleTab::Comments,
                title: if node.title.trim().is_empty() { "Comment".to_string() } else { node.title.clone() },
                snippet: node.content.clone(),
                node_id: Some(node.id),
                character_id: None,
                comment_author: node.comment_author.clone(),
                comment_created_at: node.comment_created_at.clone(),
            });
        }
        for node in &project.nodes {
            if let Some(note) = node.comment_note.as_deref().filter(|note| !note.trim().is_empty()) {
                entries.push(BibleEntry {
                    tab: BibleTab::Comments,
                    title: node.title.clone(),
                    snippet: note.to_string(),
                    node_id: Some(node.id),
                    character_id: None,
                    comment_author: None,
                    comment_created_at: None,
                });
            }
        }
    }
    if matches!(tab, BibleTab::All | BibleTab::Materials) {
        for node in project.nodes.iter().filter(|node| node.kind == NodeKind::Material) {
            let path = node.material_path.as_deref().unwrap_or("");
            let file_name = path.rsplit(['/', '\\']).next().filter(|name| !name.is_empty()).unwrap_or("");
            let kind = match node.material_kind.unwrap_or_else(|| crate::graph::infer_material_kind(path)) {
                crate::graph::MaterialKind::Image => "image",
                crate::graph::MaterialKind::Audio => "audio",
                crate::graph::MaterialKind::Storyboard => "storyboard",
                crate::graph::MaterialKind::Other => "other",
            };
            let snippet = if path.is_empty() { kind.to_string() } else { format!("{kind} · {path}") };
            let title = if !node.title.trim().is_empty() {
                node.title.clone()
            } else if !file_name.is_empty() {
                file_name.to_string()
            } else {
                "Material".to_string()
            };
            entries.push(BibleEntry {
                tab: BibleTab::Materials,
                title,
                snippet,
                node_id: Some(node.id),
                character_id: None,
                comment_author: None,
                comment_created_at: None,
            });
        }
    }
    if matches!(tab, BibleTab::All | BibleTab::Drawings) {
        for node in project.nodes.iter().filter(|node| node.kind == NodeKind::Drawing) {
            let title = if node.title.trim().is_empty() { "Drawing".to_string() } else { node.title.clone() };
            let snippet = format!("{} strokes", node.drawing_strokes.len());
            entries.push(BibleEntry {
                tab: BibleTab::Drawings,
                title,
                snippet,
                node_id: Some(node.id),
                character_id: None,
                comment_author: None,
                comment_created_at: None,
            });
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
                    comment_author: None,
                    comment_created_at: None,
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
                comment_author: None,
                comment_created_at: None,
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
                comment_author: None,
                comment_created_at: None,
            });
        }
    }
    apply_filters(entries, query, "", "")
}

pub fn build_entries_filtered(project: &LoreCraftProject, tab: BibleTab, query: &str, author: &str, date: &str) -> Vec<BibleEntry> {
    let entries = build_entries(project, tab, "");
    apply_filters(entries, query, author, date)
}

fn apply_filters(entries: Vec<BibleEntry>, query: &str, author: &str, date: &str) -> Vec<BibleEntry> {
    let query = query.trim().to_lowercase();
    let author = author.trim().to_lowercase();
    let date = date.trim().to_lowercase();
    entries
        .into_iter()
        .filter(|entry| {
            let meta_matches = query.is_empty()
                || entry.title.to_lowercase().contains(&query)
                || entry.snippet.to_lowercase().contains(&query)
                || entry.comment_author.as_deref().is_some_and(|value| value.to_lowercase().contains(&query))
                || entry.comment_created_at.as_deref().is_some_and(|value| value.to_lowercase().contains(&query));
            let comment_matches = entry.tab != BibleTab::Comments
                || ((author.is_empty() || entry.comment_author.as_deref().is_some_and(|value| value.to_lowercase().contains(&author)))
                    && (date.is_empty() || entry.comment_created_at.as_deref().is_some_and(|value| value.to_lowercase().contains(&date))));
            meta_matches && comment_matches
        })
        .collect()
}

fn variable_kind_label(lang: crate::i18n::Lang, kind: &VariableKind) -> &'static str {
    match kind {
        VariableKind::Bool => t(lang, "bible.variables.kind_bool"),
        VariableKind::Int => t(lang, "bible.variables.kind_int"),
        VariableKind::String => t(lang, "bible.variables.kind_string"),
    }
}

const BIBLE_FILTER_ROW_HEIGHT: f32 = 24.0;

fn render_variables_tab(app: &mut LoreCraftApp, ui: &mut egui::Ui) {
    let lang = app.lang;
    let palette = crate::theme::palette(ui.ctx());
    let max_height = ui.available_height();
    egui::ScrollArea::vertical().id_salt("story_bible_scroll").max_height(max_height).auto_shrink([false, false]).show(ui, |ui| {
        ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
        if ui.small_button(t(lang, "bible.variables.add")).clicked() {
            app.project.add_variable(String::new(), VariableKind::Bool, "false".to_string(), String::new());
        }
        ui.separator();
        if app.project.variables.is_empty() {
            ui.add_space(8.0);
            ui.label(egui::RichText::new(t(lang, "bible.variables.empty")).color(palette.muted));
            return;
        }
        let mut delete_id = None;
        for variable in &mut app.project.variables {
            let row_width = ui.available_width().max(160.0);
            ui.allocate_ui_with_layout(egui::vec2(row_width, 0.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                ui.set_max_width(row_width);
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                ui.horizontal(|ui| {
                    let delete_width = 24.0;
                    let type_width = 78.0;
                    let spacing = ui.spacing().item_spacing.x;
                    let name_width = (ui.available_width() - type_width - delete_width - spacing * 2.0).max(80.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut variable.name)
                            .hint_text(egui::RichText::new(t(lang, "bible.variables.name_hint")).color(palette.muted))
                            .desired_width(name_width),
                    )
                    .on_hover_text(t(lang, "bible.variables.name"));
                    egui::ComboBox::from_id_salt(("bible_variable_kind", variable.id))
                        .width(type_width)
                        .selected_text(variable_kind_label(lang, &variable.kind))
                        .show_ui(ui, |ui| {
                            for kind in [VariableKind::Bool, VariableKind::Int, VariableKind::String] {
                                if ui.selectable_label(variable.kind == kind, variable_kind_label(lang, &kind)).clicked() && variable.kind != kind {
                                    variable.kind = kind;
                                    variable.default_value = match variable.kind {
                                        VariableKind::Bool => "false".to_string(),
                                        VariableKind::Int => "0".to_string(),
                                        VariableKind::String => String::new(),
                                    };
                                }
                            }
                        });
                    if ui.add_sized([delete_width, 22.0], egui::Button::new("×")).on_hover_text(t(lang, "bible.variables.delete")).clicked() {
                        delete_id = Some(variable.id);
                    }
                });
                ui.horizontal(|ui| {
                    let default_width = 130.0;
                    let spacing = ui.spacing().item_spacing.x;
                    match variable.kind {
                        VariableKind::Bool => {
                            ui.allocate_ui_with_layout(egui::vec2(default_width, 20.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                ui.set_min_width(default_width);
                                let mut checked = variable.default_value.eq_ignore_ascii_case("true");
                                let label_text = if checked { "true" } else { "false" };
                                if ui.checkbox(&mut checked, label_text).changed() {
                                    variable.default_value = if checked { "true" } else { "false" }.to_string();
                                }
                            });
                        }
                        VariableKind::Int | VariableKind::String => {
                            ui.add(
                                egui::TextEdit::singleline(&mut variable.default_value)
                                    .hint_text(egui::RichText::new(t(lang, "bible.variables.default")).color(palette.muted))
                                    .desired_width(default_width),
                            );
                        }
                    }
                    let description_width = (ui.available_width() - spacing).max(80.0);
                    ui.add(
                        egui::TextEdit::singleline(&mut variable.description)
                            .hint_text(egui::RichText::new(t(lang, "bible.variables.description_hint")).color(palette.muted))
                            .desired_width(description_width),
                    );
                });
            });
            ui.separator();
        }
        if let Some(id) = delete_id {
            app.project.delete_variable(id);
        }
    });
}

pub fn show(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.show_story_bible {
        return;
    }
    if ctx.input(|input| input.key_pressed(egui::Key::Escape)) {
        app.show_story_bible = false;
        return;
    }
    let entries = if app.bible_tab == BibleTab::Variables {
        Vec::new()
    } else {
        build_entries_filtered(&app.project, app.bible_tab, &app.bible_query, &app.bible_comment_author, &app.bible_comment_date)
    };
    let mut open = app.show_story_bible;
    egui::Window::new(t(app.lang, "bible.title"))
        .id(egui::Id::new("story_bible_window"))
        .fixed_size(egui::vec2(520.0, 460.0))
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .order(egui::Order::Foreground)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
            let filter_width = ui.available_width();
            ui.allocate_ui_with_layout(
                egui::vec2(filter_width, BIBLE_FILTER_ROW_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    if app.bible_tab != BibleTab::Variables {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.bible_query)
                                .id(egui::Id::new("story_bible_search"))
                                .hint_text(t(app.lang, "bible.search"))
                                .desired_width(ui.available_width() - 28.0),
                        );
                        if ui.small_button("×").clicked() {
                            app.bible_query.clear();
                        }
                    }
                },
            );
            ui.horizontal_wrapped(|ui| {
                for tab in BibleTab::ALL {
                    if ui.selectable_label(app.bible_tab == tab, t(app.lang, tab.label_key())).clicked() {
                        app.bible_tab = tab;
                    }
                }
            });
            ui.allocate_ui_with_layout(
                egui::vec2(filter_width, BIBLE_FILTER_ROW_HEIGHT),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    if matches!(app.bible_tab, BibleTab::All | BibleTab::Comments) {
                        ui.add(
                            egui::TextEdit::singleline(&mut app.bible_comment_author)
                                .id(egui::Id::new("story_bible_author"))
                                .hint_text(t(app.lang, "bible.filter_author")),
                        );
                        ui.add(
                            egui::TextEdit::singleline(&mut app.bible_comment_date)
                                .id(egui::Id::new("story_bible_date"))
                                .hint_text(t(app.lang, "bible.filter_date")),
                        );
                    }
                },
            );
            ui.separator();
            if app.bible_tab == BibleTab::Variables {
                render_variables_tab(app, ui);
                return;
            }
            let max_height = ui.available_height();
            egui::ScrollArea::vertical().id_salt("story_bible_scroll").max_height(max_height).auto_shrink([false, false]).show(ui, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                if entries.is_empty() {
                    ui.label(t(app.lang, "bible.empty"));
                }
                for entry in &entries {
                    let width = ui.available_width();
                    let meta = match (entry.comment_author.as_deref(), entry.comment_created_at.as_deref()) {
                        (Some(author), Some(date)) => Some(format!("{author} · {date}")),
                        (Some(author), None) => Some(author.to_string()),
                        (None, Some(date)) => Some(date.to_string()),
                        (None, None) => None,
                    };
                    let row_height = if meta.is_some() { 54.0 } else { 36.0 };
                    let response = ui
                        .allocate_ui_with_layout(egui::vec2(width, row_height), egui::Layout::top_down(egui::Align::Min), |ui| {
                            let title = ui.add_sized(
                                [width, 18.0],
                                egui::Label::new(egui::RichText::new(&entry.title).strong()).truncate().sense(egui::Sense::click()),
                            );
                            ui.add_sized([width, 18.0], egui::Label::new(&entry.snippet).truncate());
                            if let Some(meta) = &meta {
                                let muted = crate::theme::palette(ui.ctx()).muted;
                                ui.add_sized([width, 14.0], egui::Label::new(egui::RichText::new(meta).small().color(muted)).truncate());
                            }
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
    fn comment_notes_are_listed_and_searchable() {
        let mut project = LoreCraftProject::new_empty("Start");
        project.nodes[0].comment_note = Some("Reviewer asks for foreshadowing".into());
        let entries = build_entries(&project, BibleTab::Comments, "");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].snippet, "Reviewer asks for foreshadowing");
        assert_eq!(build_entries(&project, BibleTab::All, "FORESHADOWING").len(), 1);
        assert!(build_entries(&project, BibleTab::Comments, "missing").is_empty());
    }

    #[test]
    fn standalone_comments_are_listed_and_filtered_by_author_and_date() {
        let mut project = LoreCraftProject::new_empty("Start");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let comment = project.add_typed_branch(scene, NodeKind::Comment, 0.0, "Note", "Comment").unwrap();
        let node = project.node_mut(comment).unwrap();
        node.content = "Foreshadow the storm".into();
        node.comment_author = Some("Ada".into());
        node.comment_created_at = Some("2025-02-03".into());
        assert_eq!(build_entries(&project, BibleTab::Comments, "").len(), 1);
        assert_eq!(build_entries_filtered(&project, BibleTab::Comments, "", "ada", "").len(), 1);
        assert_eq!(build_entries_filtered(&project, BibleTab::Comments, "", "", "2025-02").len(), 1);
        assert!(build_entries_filtered(&project, BibleTab::Comments, "", "Grace", "").is_empty());
        assert_eq!(build_entries_filtered(&project, BibleTab::All, "storm", "", "").len(), 1);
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
    #[test]
    fn material_nodes_are_listed_in_story_bible() {
        let mut project = LoreCraftProject::new_empty("Start");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let material = project.add_typed_branch(scene, NodeKind::Material, 0.0, "Material", "Material").unwrap();
        {
            let node = project.node_mut(material).unwrap();
            node.title = "Cover Art".into();
            node.material_path = Some("Start_assets/cover.png".into());
            node.material_kind = Some(crate::graph::MaterialKind::Image);
        }
        let entries = build_entries(&project, BibleTab::Materials, "");
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].title, "Cover Art");
        assert!(entries[0].snippet.contains("image"));
        assert!(entries[0].snippet.contains("cover.png"));
        assert_eq!(build_entries(&project, BibleTab::All, "cover").len(), 1);
    }
}
