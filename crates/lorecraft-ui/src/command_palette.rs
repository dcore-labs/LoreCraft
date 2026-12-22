use crate::app::LoreCraftApp;
use crate::graph::{LoreCraftProject, NodeKind};
use crate::i18n::{node_label, t, Lang};
use crate::theme;
use eframe::egui;

#[derive(Clone, Debug)]
pub enum PaletteAction {
    SelectNode(u64),
    Save,
    FocusMode,
    ReadingMode,
    ShowStructure,
    ToggleMinimap,
    NextComment,
    PreviousComment,
    PlaytestStart,
    PlaytestSelected,
    SwitchTheme,
    ThemeDark,
    ThemePaper,
    ResetCamera,
    ToggleFont,
    StoryBible,
    Characters,
    AddTodo,
    Preferences,
}

#[derive(Clone)]
pub struct PaletteItem {
    pub title: String,
    pub category: String,
    pub action: PaletteAction,
}

fn command_item(lang: Lang, title_key: &'static str, category_key: &'static str, action: PaletteAction) -> PaletteItem {
    PaletteItem { title: t(lang, title_key).to_string(), category: t(lang, category_key).to_string(), action }
}

pub fn collect_items(project: &LoreCraftProject, lang: Lang) -> Vec<PaletteItem> {
    let mut items = vec![
        command_item(lang, "file.save", "menu.file", PaletteAction::Save),
        command_item(lang, "menu.focus", "menu.view", PaletteAction::FocusMode),
        command_item(lang, "view.reading_mode", "menu.view", PaletteAction::ReadingMode),
        command_item(lang, "menu.show_structure", "menu.view", PaletteAction::ShowStructure),
        command_item(lang, "view.minimap", "menu.view", PaletteAction::ToggleMinimap),
        command_item(lang, "comment.next", "menu.view", PaletteAction::NextComment),
        command_item(lang, "comment.prev", "menu.view", PaletteAction::PreviousComment),
        command_item(lang, "playtest.from_start", "menu.playtest", PaletteAction::PlaytestStart),
        command_item(lang, "playtest.from_selected", "menu.playtest", PaletteAction::PlaytestSelected),
        command_item(lang, "view.switch_theme", "menu.view", PaletteAction::SwitchTheme),
        command_item(lang, "view.theme_dark", "menu.view", PaletteAction::ThemeDark),
        command_item(lang, "view.theme_paper", "menu.view", PaletteAction::ThemePaper),
        command_item(lang, "view.reset_camera", "menu.view", PaletteAction::ResetCamera),
        command_item(lang, "view.toggle_font", "menu.view", PaletteAction::ToggleFont),
        command_item(lang, "menu.story_bible", "menu.edit", PaletteAction::StoryBible),
        command_item(lang, "menu.characters", "menu.edit", PaletteAction::Characters),
        command_item(lang, "menu.add_todo", "menu.edit", PaletteAction::AddTodo),
        command_item(lang, "preferences...", "menu.edit", PaletteAction::Preferences),
    ];

    for node in &project.nodes {
        let kind_label = node_label(node.kind, lang);
        let title = if node.title.trim().is_empty() { format!("{} #{}", kind_label, node.id) } else { format!("{} — {}", kind_label, node.title) };
        items.push(PaletteItem { title, category: kind_label.to_string(), action: PaletteAction::SelectNode(node.id) });
    }

    items
}

pub fn filter_items(items: &[PaletteItem], query: &str) -> Vec<PaletteItem> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return items.to_vec();
    }
    items.iter().filter(|item| item.title.to_lowercase().contains(&query) || item.category.to_lowercase().contains(&query)).cloned().collect()
}

fn set_theme(app: &mut LoreCraftApp, ctx: &egui::Context, mode: theme::ThemeMode) {
    app.theme_mode = mode;
    theme::configure_theme(ctx, mode);
    let mut prefs = crate::i18n::load_prefs();
    prefs.theme = mode;
    crate::i18n::save_prefs(&prefs);
}

pub fn run_action(app: &mut LoreCraftApp, action: PaletteAction, ctx: &egui::Context) {
    match action {
        PaletteAction::SelectNode(id) => {
            app.select_and_center(id);
        }
        PaletteAction::Save => {
            app.save_current_project();
        }
        PaletteAction::FocusMode => {
            app.focus_mode = !app.focus_mode;
            ctx.request_repaint();
        }
        PaletteAction::ReadingMode => {
            app.toggle_reading_mode();
        }
        PaletteAction::ShowStructure => {
            app.show_structure = !app.show_structure;
        }
        PaletteAction::ToggleMinimap => {
            app.show_minimap = !app.show_minimap;
        }
        PaletteAction::NextComment => {
            app.navigate_comment(true);
        }
        PaletteAction::PreviousComment => {
            app.navigate_comment(false);
        }
        PaletteAction::PlaytestStart => {
            if let Some(id) = crate::playtest::story_start(&app.project) {
                app.playtest.start(id);
            }
        }
        PaletteAction::PlaytestSelected => {
            if let Some(id) = app.active_id {
                app.playtest.start(id);
            }
        }
        PaletteAction::SwitchTheme => {
            let next = match app.theme_mode {
                theme::ThemeMode::Dark => theme::ThemeMode::Paper,
                theme::ThemeMode::Paper => theme::ThemeMode::Dark,
            };
            set_theme(app, ctx, next);
        }
        PaletteAction::ThemeDark => {
            set_theme(app, ctx, theme::ThemeMode::Dark);
        }
        PaletteAction::ThemePaper => {
            set_theme(app, ctx, theme::ThemeMode::Paper);
        }
        PaletteAction::ResetCamera => {
            app.center_active();
        }
        PaletteAction::ToggleFont => {
            app.cycle_font(ctx);
        }
        PaletteAction::StoryBible => {
            app.show_story_bible = !app.show_story_bible;
        }
        PaletteAction::Characters => {
            app.left_tab = crate::app::LeftTab::Characters;
            app.focus_mode = false;
        }
        PaletteAction::AddTodo => {
            let source = app
                .active_id
                .filter(|id| app.project.node(*id).is_some_and(|node| node.kind != NodeKind::TitlePage))
                .or_else(|| app.project.nodes.iter().find(|node| node.kind != NodeKind::TitlePage).map(|node| node.id));
            if let Some(source) = source {
                if let Some(id) = app.add_branch(source, NodeKind::Todo) {
                    app.select_and_center(id);
                }
            }
        }
        PaletteAction::Preferences => {
            app.show_preferences = !app.show_preferences;
        }
    }
}

pub fn open(app: &mut LoreCraftApp, ctx: &egui::Context) {
    app.command_palette_open = true;
    app.command_palette_query.clear();
    app.command_palette_selected = 0;
    ctx.request_repaint();
}

pub fn toggle(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if app.command_palette_open {
        app.command_palette_open = false;
        app.command_palette_query.clear();
        app.command_palette_selected = 0;
        ctx.request_repaint();
    } else {
        open(app, ctx);
    }
}

pub fn show(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.command_palette_open {
        return;
    }
    let lang = app.lang;
    let items = collect_items(&app.project, lang);
    let filtered = filter_items(&items, &app.command_palette_query);

    if app.command_palette_selected >= filtered.len() {
        app.command_palette_selected = filtered.len().saturating_sub(1);
    }

    let mut close = false;
    let mut execute_action = None;

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        close = true;
    }
    let down_pressed = ctx.input(|i| i.key_pressed(egui::Key::ArrowDown));
    let up_pressed = ctx.input(|i| i.key_pressed(egui::Key::ArrowUp));
    let enter_pressed = ctx.input(|i| i.key_pressed(egui::Key::Enter));

    if down_pressed && !filtered.is_empty() {
        app.command_palette_selected = (app.command_palette_selected + 1) % filtered.len();
    }
    if up_pressed && !filtered.is_empty() {
        app.command_palette_selected = (app.command_palette_selected + filtered.len() - 1) % filtered.len();
    }
    if enter_pressed {
        if let Some(item) = filtered.get(app.command_palette_selected) {
            execute_action = Some(item.action.clone());
            close = true;
        }
    }

    let palette = theme::palette(ctx);
    let window_response = egui::Window::new(t(lang, "palette.title"))
        .id(egui::Id::new("command_palette_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .fixed_size(egui::vec2(520.0, 360.0))
        .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, -80.0))
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                let response = ui.add(
                    egui::TextEdit::singleline(&mut app.command_palette_query)
                        .id(egui::Id::new("command_palette_input"))
                        .hint_text(t(lang, "palette.search"))
                        .desired_width(ui.available_width()),
                );
                if !response.has_focus() {
                    response.request_focus();
                }
                if response.changed() {
                    app.command_palette_selected = 0;
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                if filtered.is_empty() {
                    ui.label(t(lang, "palette.empty"));
                }
                for (index, item) in filtered.iter().enumerate() {
                    let selected = index == app.command_palette_selected;
                    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 26.0), egui::Sense::click());
                    if selected {
                        ui.painter().rect_filled(rect, 4.0, palette.selected);
                    } else if response.hovered() {
                        ui.painter().rect_filled(rect, 4.0, palette.hover);
                    }
                    let painter = ui.painter().with_clip_rect(rect);
                    painter.text(
                        rect.left_center() + egui::vec2(8.0, 0.0),
                        egui::Align2::LEFT_CENTER,
                        &item.title,
                        egui::FontId::proportional(13.0),
                        palette.text,
                    );
                    painter.text(
                        rect.right_center() + egui::vec2(-8.0, 0.0),
                        egui::Align2::RIGHT_CENTER,
                        &item.category,
                        egui::FontId::proportional(11.0),
                        palette.muted,
                    );
                    if response.clicked() {
                        execute_action = Some(item.action.clone());
                        close = true;
                    }
                }
            });
        });

    if let Some(window) = window_response {
        let clicked_outside = ctx.input(|i| i.pointer.any_click() && i.pointer.interact_pos().is_some_and(|pos| !window.response.rect.contains(pos)));
        if clicked_outside {
            close = true;
        }
    }

    if let Some(action) = execute_action {
        run_action(app, action, ctx);
    }
    if close {
        app.command_palette_open = false;
        app.command_palette_query.clear();
        app.command_palette_selected = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graph::{LoreCraftProject, NodeKind};

    #[test]
    fn command_palette_substring_and_empty_filtering() {
        crate::i18n::_init_maps();
        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.add_node(NodeKind::Scene, "Dark Harbor", [0.0, 0.0]);
        let items = collect_items(&project, Lang::En);
        assert!(items.len() > 5);

        let empty_filtered = filter_items(&items, "");
        assert_eq!(empty_filtered.len(), items.len());

        let harbor_filtered = filter_items(&items, "HARBOR");
        assert!(harbor_filtered.iter().any(|i| matches!(i.action, PaletteAction::SelectNode(id) if id == scene)));

        let kind_filtered = filter_items(&items, "scene");
        assert!(kind_filtered.iter().any(|i| matches!(i.action, PaletteAction::SelectNode(id) if id == scene)));

        let no_match = filter_items(&items, "zzzzzzzz");
        assert!(no_match.is_empty());

        let save_filtered = filter_items(&items, "save");
        assert!(save_filtered.iter().any(|i| matches!(i.action, PaletteAction::Save)));
    }
}
