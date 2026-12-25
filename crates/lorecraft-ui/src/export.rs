use crate::app::LoreCraftApp;
use crate::i18n::t;
use eframe::egui;
use lorecraft_core::export::{count_export_nodes, generate_export_text_with_options, ExportOptions};
use lorecraft_core::graph::{LoreCraftProject, NodeKind, WorkspaceProfile};
use rfd::FileDialog;
use std::fs::write;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Markdown,
    Fountain,
    Json,
    EngineJson,
    Text,
}

impl ExportFormat {
    const ALL: [Self; 5] = [Self::Markdown, Self::Fountain, Self::Json, Self::EngineJson, Self::Text];

    pub fn from_profile(profile: WorkspaceProfile) -> Self {
        match profile {
            WorkspaceProfile::Game => Self::EngineJson,
            WorkspaceProfile::Screenplay => Self::Fountain,
            WorkspaceProfile::Novel => Self::Markdown,
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Self::Markdown => "md",
            Self::Fountain => "fountain",
            Self::Json => "json",
            Self::EngineJson => "engine-json",
            Self::Text => "txt",
        }
    }

    fn label_key(self) -> &'static str {
        match self {
            Self::Markdown => "menu.export_md",
            Self::Fountain => "menu.export_fountain",
            Self::Json => "export.format_json",
            Self::EngineJson => "export.format_engine_json",
            Self::Text => "menu.export_txt",
        }
    }
}

fn chapter_titles(project: &LoreCraftProject) -> Vec<String> {
    project.nodes.iter().filter(|node| node.kind == NodeKind::Chapter).map(|node| node.title.clone()).collect()
}

fn current_options(app: &LoreCraftApp, chapter_count: usize) -> ExportOptions {
    let chapter_range = if app.export_chapter_filter && chapter_count > 1 {
        let start = app.export_chapter_start.min(chapter_count - 1);
        let end = app.export_chapter_end.min(chapter_count - 1);
        Some((start.min(end) + 1, start.max(end) + 1))
    } else {
        None
    };
    ExportOptions { include_comments: app.export_include_comments, include_todos: app.export_include_todos, chapter_range }
}

pub fn render_export_options(app: &mut LoreCraftApp, ctx: &egui::Context) {
    if !app.show_export_options {
        return;
    }
    let lang = app.lang;
    let chapters = chapter_titles(&app.project);
    let chapter_count = chapters.len();
    let mut open = app.show_export_options;
    let mut do_export = false;
    let mut cancel = false;

    egui::Window::new(t(lang, "export.modal.title"))
        .id(egui::Id::new("export_options_window"))
        .order(egui::Order::Foreground)
        .collapsible(false)
        .resizable(false)
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .open(&mut open)
        .show(ctx, |ui| {
            ui.set_width(360.0);
            ui.spacing_mut().item_spacing.y = 8.0;

            ui.horizontal(|ui| {
                ui.label(t(lang, "export.format"));
                egui::ComboBox::from_id_salt("export_format_combo").selected_text(t(lang, app.export_format.label_key())).show_ui(ui, |ui| {
                    for format in ExportFormat::ALL {
                        ui.selectable_value(&mut app.export_format, format, t(lang, format.label_key()));
                    }
                });
            });

            ui.checkbox(&mut app.export_include_comments, t(lang, "export.include_comments"));
            ui.checkbox(&mut app.export_include_todos, t(lang, "export.include_todos"));

            ui.label(t(lang, "export.chapters"));
            if chapter_count > 1 {
                let start = app.export_chapter_start.min(chapter_count - 1);
                let end = app.export_chapter_end.min(chapter_count - 1);
                app.export_chapter_start = start;
                app.export_chapter_end = end;
                ui.horizontal(|ui| {
                    if ui.selectable_label(!app.export_chapter_filter, t(lang, "export.chapters_all")).clicked() {
                        app.export_chapter_filter = false;
                    }
                    ui.label(t(lang, "export.chapters_from"));
                    egui::ComboBox::from_id_salt("export_chapter_start_combo")
                        .selected_text(format!("{} {}", start + 1, chapters.get(start).map(String::as_str).unwrap_or("")))
                        .show_ui(ui, |ui| {
                            for index in 0..chapter_count {
                                let label = format!("{} {}", index + 1, chapters.get(index).map(String::as_str).unwrap_or(""));
                                if ui.selectable_label(start == index, label).clicked() {
                                    app.export_chapter_start = index;
                                    app.export_chapter_filter = true;
                                }
                            }
                        });
                    ui.label(t(lang, "export.chapters_to"));
                    egui::ComboBox::from_id_salt("export_chapter_end_combo")
                        .selected_text(format!("{} {}", end + 1, chapters.get(end).map(String::as_str).unwrap_or("")))
                        .show_ui(ui, |ui| {
                            for index in 0..chapter_count {
                                let label = format!("{} {}", index + 1, chapters.get(index).map(String::as_str).unwrap_or(""));
                                if ui.selectable_label(end == index, label).clicked() {
                                    app.export_chapter_end = index;
                                    app.export_chapter_filter = true;
                                }
                            }
                        });
                });
            } else {
                ui.label(t(lang, "export.chapters_all"));
            }

            ui.separator();
            let options = current_options(app, chapter_count);
            let count = count_export_nodes(&app.project, app.export_format.extension(), options);
            ui.label(t(lang, "export.summary").replace("{count}", &count.to_string()));

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                if ui.button(t(lang, "modal.cancel")).clicked() {
                    cancel = true;
                }
                if ui.button(t(lang, "export.button")).clicked() {
                    do_export = true;
                }
            });
        });

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        cancel = true;
    }
    if do_export {
        open = false;
    }
    if cancel {
        open = false;
    }
    app.show_export_options = open;

    if do_export {
        let options = current_options(app, chapter_count);
        let format = app.export_format;
        if let Some(res) = export_project_dialog(&app.project, format, options) {
            match res {
                Ok(name) => app.status_msg = format!("{}: {}", t(app.lang, "file.exported"), name),
                Err(err) => app.status_msg = err,
            }
        }
    }
}

pub fn export_project_dialog(project: &LoreCraftProject, format: ExportFormat, options: ExportOptions) -> Option<Result<String, String>> {
    let title = project
        .nodes
        .iter()
        .find(|node| node.kind == lorecraft_core::graph::NodeKind::TitlePage)
        .and_then(|node| node.title_page.as_ref())
        .map(|meta| meta.title.as_str())
        .filter(|title| !title.trim().is_empty())
        .unwrap_or(&project.project_name);
    let safe_title = crate::storage::sanitize_filename(title);
    let default_name = format!("{}.{}", safe_title, format.extension());
    let file_dialog = FileDialog::new()
        .set_title("Export Project")
        .add_filter("Markdown", &["md"])
        .add_filter("Fountain", &["fountain"])
        .add_filter("Text", &["txt"])
        .add_filter("Project JSON", &["json"])
        .add_filter("Engine JSON", &["engine-json"])
        .set_file_name(default_name);

    match file_dialog.save_file() {
        Some(path) => {
            let extension = path.extension().and_then(|s| s.to_str()).unwrap_or(format.extension());
            let filename = path.to_string_lossy().to_string();

            let Some(text) = generate_export_text_with_options(project, extension, options) else {
                return Some(Err("Unsupported export format".to_string()));
            };

            match write(&filename, &text) {
                Ok(_) => Some(Ok(path.file_name().and_then(|name| name.to_str()).unwrap_or("export").to_string())),
                Err(e) => Some(Err(format!("Failed to write file: {}", e))),
            }
        }
        None => None,
    }
}
