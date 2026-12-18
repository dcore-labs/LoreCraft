use lorecraft_core::graph::LoreCraftProject;
pub use lorecraft_core::storage::*;
use std::fs;
use std::path::{Path, PathBuf};

pub fn pick_new_project_path(suggested_name: &str) -> Option<PathBuf> {
    let safe: String =
        suggested_name.chars().filter(|character| !matches!(character, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|')).collect();
    let safe = safe.trim();
    let safe = if safe.is_empty() { "untitled" } else { safe };
    rfd::FileDialog::new().add_filter("LoreCraft Project", &["lorecraft"]).set_file_name(format!("{safe}.lorecraft")).save_file()
}

pub fn pick_open_project_path() -> Option<PathBuf> {
    rfd::FileDialog::new().add_filter("LoreCraft Project", &["lorecraft"]).pick_file()
}

const RECENT_FILE: &str = "lorecraft_recent.json";
pub const AUTOSAVE_FILE: &str = "lorecraft_autosave.lorecraft";
const AUTOSAVE_PATH_FILE: &str = "lorecraft_autosave.path";

pub fn write_autosave(project: &LoreCraftProject, source_path: Option<&Path>) -> Result<(), String> {
    let path = Path::new(AUTOSAVE_FILE);
    let temporary = Path::new("lorecraft_autosave.tmp");
    let backup = Path::new("lorecraft_autosave.bak");
    let json = serde_json::to_string_pretty(project).map_err(|e| format!("Serialization failed: {e}"))?;
    fs::write(temporary, json).map_err(|e| format!("Autosave write failed: {e}"))?;
    if path.exists() {
        if backup.exists() {
            fs::remove_file(backup).map_err(|e| format!("Backup cleanup failed: {e}"))?;
        }
        fs::rename(path, backup).map_err(|e| format!("Autosave backup failed: {e}"))?;
    }
    if let Err(error) = fs::rename(temporary, path) {
        if backup.exists() {
            let _ = fs::rename(backup, path);
        }
        return Err(format!("Autosave replacement failed: {error}"));
    }
    let _ = fs::remove_file(backup);
    if let Some(source_path) = source_path {
        fs::write(AUTOSAVE_PATH_FILE, source_path.to_string_lossy().as_ref()).map_err(|e| format!("Autosave path write failed: {e}"))?;
    } else {
        let _ = fs::remove_file(AUTOSAVE_PATH_FILE);
    }
    Ok(())
}

pub fn autosave_exists() -> bool {
    Path::new(AUTOSAVE_FILE).is_file() || Path::new("lorecraft_autosave.bak").is_file()
}

pub fn remove_autosave() {
    let _ = fs::remove_file(AUTOSAVE_FILE);
    let _ = fs::remove_file("lorecraft_autosave.tmp");
    let _ = fs::remove_file("lorecraft_autosave.bak");
    let _ = fs::remove_file(AUTOSAVE_PATH_FILE);
}

pub fn load_autosave_source_path() -> Option<PathBuf> {
    let path = fs::read_to_string(AUTOSAVE_PATH_FILE).ok()?;
    let path = path.trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

pub fn load_autosave() -> Result<LoreCraftProject, String> {
    let path = if Path::new(AUTOSAVE_FILE).is_file() { Path::new(AUTOSAVE_FILE) } else { Path::new("lorecraft_autosave.bak") };
    load_project(path)
}

pub fn autosave_info() -> Option<(String, usize)> {
    let project = load_autosave().ok()?;
    let name = if project.project_name.trim().is_empty() { "tab.untitled".to_string() } else { project.project_name };
    Some((name, project.nodes.len()))
}

pub fn load_recent() -> Vec<PathBuf> {
    let Ok(text) = fs::read_to_string(RECENT_FILE) else {
        return Vec::new();
    };
    let list: Vec<PathBuf> = serde_json::from_str(&text).unwrap_or_default();
    list.into_iter().filter(|p| p.exists()).collect()
}

pub fn add_recent(path: &Path) {
    let mut list = load_recent();
    list.retain(|p| p != path);
    list.insert(0, path.to_path_buf());
    list.truncate(5);
    if let Ok(json) = serde_json::to_string_pretty(&list) {
        let _ = fs::write(RECENT_FILE, json);
    }
}
