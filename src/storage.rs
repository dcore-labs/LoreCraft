use crate::graph::{GraphNode, LoreCraftProject, NodeKind};
use std::fs;
use std::path::{Path, PathBuf};

const RECENT_FILE: &str = "lorecraft_recent.json";
pub const AUTOSAVE_FILE: &str = "lorecraft_autosave.lorecraft";
const AUTOSAVE_PATH_FILE: &str = "lorecraft_autosave.path";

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

pub fn save_project(path: &Path, project: &LoreCraftProject) -> Result<(), String> {
    let json = serde_json::to_string_pretty(project).map_err(|e| format!("Ошибка сериализации: {}", e))?;
    fs::write(path, json).map_err(|e| format!("Ошибка записи: {}", e))
}

pub fn write_autosave(project: &LoreCraftProject, source_path: Option<&Path>) -> Result<(), String> {
    let path = Path::new(AUTOSAVE_FILE);
    let temporary = Path::new("lorecraft_autosave.tmp");
    let backup = Path::new("lorecraft_autosave.bak");
    let json = serde_json::to_string_pretty(project).map_err(|e| format!("Ошибка сериализации: {}", e))?;
    fs::write(temporary, json).map_err(|e| format!("Ошибка записи автосохранения: {}", e))?;
    if path.exists() {
        if backup.exists() {
            fs::remove_file(backup).map_err(|e| format!("Ошибка очистки резервной копии: {}", e))?;
        }
        fs::rename(path, backup).map_err(|e| format!("Ошибка подготовки автосохранения: {}", e))?;
    }
    if let Err(error) = fs::rename(temporary, path) {
        if backup.exists() {
            let _ = fs::rename(backup, path);
        }
        return Err(format!("Ошибка замены автосохранения: {}", error));
    }
    let _ = fs::remove_file(backup);
    if let Some(source_path) = source_path {
        fs::write(AUTOSAVE_PATH_FILE, source_path.to_string_lossy().as_ref()).map_err(|e| format!("Ошибка записи пути автосохранения: {}", e))?;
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

pub fn load_project(path: &Path) -> Result<LoreCraftProject, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Ошибка чтения: {}", e))?;
    let mut project: LoreCraftProject = serde_json::from_str(&text).map_err(|e| format!("Неверный формат .lorecraft: {}", e))?;
    if project.nodes.is_empty() {
        project = migrate_old_cards(&text).unwrap_or(project);
    }
    project.ensure_valid();
    Ok(project)
}

/// Старый формат (cards: [{title, content}]) -> узлы цепочкой сверху вниз.
fn migrate_old_cards(text: &str) -> Option<LoreCraftProject> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let cards = value.get("cards")?.as_array()?;
    if cards.is_empty() {
        return None;
    }
    let name = value.get("project_name").and_then(|v| v.as_str()).unwrap_or("Новый мир").to_string();
    let mut project =
        LoreCraftProject { version: 1, project_name: name, nodes: Vec::new(), next_id: 1, pan: [270.0, 210.0], zoom: 1.0, characters: Vec::new() };
    let mut prev_port: Option<(u64, u64)> = None;
    for (i, card) in cards.iter().enumerate() {
        let title = card.get("title").and_then(|v| v.as_str()).unwrap_or("Сцена").to_string();
        let content = card.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let node_id = project.alloc_id();
        let port_id = project.alloc_id();
        project.nodes.push(GraphNode {
            id: node_id,
            kind: NodeKind::Scene,
            title,
            content,
            location: String::new(),
            title_page: None,
            pos: [0.0, i as f32 * 300.0],
            width: crate::graph::default_node_width(),
            outputs: vec![crate::graph::OutputPort { id: port_id, label: "Далее".to_string(), target: None }],
            lore_note: None,
            gameplay_note: None,
            reference_note: None,
            lore_hidden: false,
            gameplay_hidden: false,
            reference_hidden: false,
            state_changes: Vec::new(),
            option_mode: Default::default(),
            redirect_target: None,
        });
        if let Some((prev_node, prev_port_id)) = prev_port.take() {
            if let Some(prev) = project.node_mut(prev_node) {
                if let Some(port) = prev.outputs.iter_mut().find(|p| p.id == prev_port_id) {
                    port.target = Some(node_id);
                }
            }
        }
        prev_port = Some((node_id, port_id));
    }
    // У последнего узла выход никуда не ведёт — убираем его.
    if let Some(last) = project.nodes.last_mut() {
        last.outputs.retain(|p| p.target.is_some());
    }
    Some(project)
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
