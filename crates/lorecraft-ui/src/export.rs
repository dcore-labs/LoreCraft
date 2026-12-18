use lorecraft_core::export::generate_export_text;
use rfd::FileDialog;
use std::fs::write;

pub fn export_project_dialog(project: &lorecraft_core::graph::LoreCraftProject) -> Option<Result<String, String>> {
    let file_dialog = FileDialog::new()
        .set_title("Export Project")
        .add_filter("Markdown", &["md"])
        .add_filter("Fountain", &["fountain"])
        .add_filter("Text", &["txt"])
        .add_filter("Project JSON", &["json"])
        .add_filter("Engine JSON", &["engine-json"])
        .set_file_name(&project.project_name);

    match file_dialog.save_file() {
        Some(path) => {
            let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("md");
            let filename = path.to_string_lossy().to_string();

            let text = generate_export_text(project, extension)?;

            match write(&filename, &text) {
                Ok(_) => Some(Ok(path.file_name().and_then(|name| name.to_str()).unwrap_or("export").to_string())),
                Err(e) => Some(Err(format!("Failed to write file: {}", e))),
            }
        }
        None => None,
    }
}
