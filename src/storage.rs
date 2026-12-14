use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const RECENT_FILE: &str = "lorecraft_recent.json";

#[derive(Serialize, Deserialize, Clone)]
pub struct NoteCard {
    pub title: String,
    pub content: String,
}

#[derive(Serialize, Deserialize)]
pub struct LoreCraftProject {
    pub version: u32,
    pub project_name: String,
    pub cards: Vec<NoteCard>,
}

impl LoreCraftProject {
    pub fn new_empty(name: &str) -> Self {
        Self {
            version: 1,
            project_name: name.to_string(),
            cards: vec![NoteCard {
                title: "Сцена 1".to_string(),
                content: String::new(),
            }],
        }
    }
}

pub fn pick_new_project_path() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("LoreCraft Project", &["lorecraft"])
        .set_file_name("my_world.lorecraft")
        .save_file()
}

pub fn pick_open_project_path() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .add_filter("LoreCraft Project", &["lorecraft"])
        .pick_file()
}

pub fn save_project(path: &Path, project: &LoreCraftProject) -> Result<(), String> {
    let json = serde_json::to_string_pretty(project)
        .map_err(|e| format!("Ошибка сериализации: {}", e))?;
    fs::write(path, json).map_err(|e| format!("Ошибка записи: {}", e))
}

pub fn load_project(path: &Path) -> Result<LoreCraftProject, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Ошибка чтения: {}", e))?;
    serde_json::from_str(&text).map_err(|e| format!("Неверный формат .lorecraft: {}", e))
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
