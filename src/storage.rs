use crate::graph::{GraphNode, LoreCraftProject, NodeKind, OutputPort, PROJECT_VERSION};
use std::fs;
use std::io::Write;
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
    let json = serde_json::to_vec_pretty(project).map_err(|e| format!("Serialization failed: {e}"))?;
    atomic_write(path, &json)
}

fn sibling_path(path: &Path, suffix: &str) -> Result<PathBuf, String> {
    let Some(name) = path.file_name() else {
        return Err("The project path has no file name".to_string());
    };
    let mut name = name.to_os_string();
    name.push(suffix);
    Ok(path.with_file_name(name))
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    let temporary = sibling_path(path, ".tmp")?;
    let backup = sibling_path(path, ".bak")?;
    let result = (|| {
        let mut file = fs::File::create(&temporary).map_err(|e| format!("Temporary file creation failed: {e}"))?;
        file.write_all(data).map_err(|e| format!("Temporary file write failed: {e}"))?;
        file.sync_all().map_err(|e| format!("Temporary file sync failed: {e}"))?;
        drop(file);
        if path.exists() {
            fs::copy(path, &backup).map_err(|e| format!("Project backup failed: {e}"))?;
        }
        fs::rename(&temporary, path).map_err(|e| format!("Project replacement failed: {e}"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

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

pub fn load_project(path: &Path) -> Result<LoreCraftProject, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("Project read failed: {e}"))?;
    parse_project(&text)
}

pub(crate) fn parse_project(text: &str) -> Result<LoreCraftProject, String> {
    let mut value: serde_json::Value = serde_json::from_str(text).map_err(|e| format!("Invalid .lorecraft format: {e}"))?;
    let version = value.get("version").and_then(serde_json::Value::as_u64).unwrap_or(0);
    if version > u64::from(PROJECT_VERSION) {
        return Err(format!("Project version {version} is newer than supported version {PROJECT_VERSION}"));
    }
    if version <= 1 {
        if let Some(nodes) = value.get_mut("nodes").and_then(serde_json::Value::as_array_mut) {
            for node in nodes {
                if node.get("kind").and_then(serde_json::Value::as_str) == Some("Dialogue") {
                    node["kind"] = serde_json::Value::String("Choice".into());
                }
            }
        }
    }
    let mut project: LoreCraftProject = serde_json::from_value(value).map_err(|e| format!("Invalid .lorecraft format: {e}"))?;
    if project.nodes.is_empty() {
        if let Some(mut migrated) = migrate_old_cards(text) {
            migrated.extra = project.extra;
            project = migrated;
        }
    }
    project.version = PROJECT_VERSION;
    project.repair();
    for diagnostic in project.validate() {
        eprintln!("Project diagnostic: {diagnostic:?}");
    }
    Ok(project)
}

/// Convert legacy cards into a vertical chain of scenes.
fn migrate_old_cards(text: &str) -> Option<LoreCraftProject> {
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let cards = value.get("cards")?.as_array()?;
    if cards.is_empty() {
        return None;
    }
    let name = value.get("project_name").and_then(|v| v.as_str()).unwrap_or("Untitled").to_string();
    let mut project = LoreCraftProject {
        version: 1,
        project_name: name,
        nodes: Vec::new(),
        next_id: 1,
        pan: [270.0, 210.0],
        zoom: 1.0,
        characters: Vec::new(),
        next_character_id: 1,
        extra: Default::default(),
    };
    let mut prev_port: Option<(u64, u64)> = None;
    for (i, card) in cards.iter().enumerate() {
        let title = card.get("title").and_then(|v| v.as_str()).unwrap_or("Scene").to_string();
        let content = card.get("content").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let node_id = project.alloc_id();
        let port_id = project.alloc_id();
        let mut node = GraphNode::new(node_id, NodeKind::Scene, title);
        node.content = content;
        node.pos = [0.0, i as f32 * 300.0];
        node.outputs.push(OutputPort { id: port_id, label: "Continue".into(), target: None });
        project.nodes.push(node);
        if let Some((prev_node, prev_port_id)) = prev_port.take() {
            if let Some(prev) = project.node_mut(prev_node) {
                if let Some(port) = prev.outputs.iter_mut().find(|p| p.id == prev_port_id) {
                    port.target = Some(node_id);
                }
            }
        }
        prev_port = Some((node_id, port_id));
    }
    // The last legacy card has no successor.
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_directory() -> Result<PathBuf, String> {
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
        let directory = std::env::temp_dir().join(format!("lorecraft-save-test-{}-{unique}", std::process::id()));
        fs::create_dir(&directory).map_err(|e| e.to_string())?;
        Ok(directory)
    }

    #[test]
    fn rejects_future_project_version() -> Result<(), String> {
        let directory = test_directory()?;
        let path = directory.join("future.lorecraft");
        let result = (|| {
            fs::write(&path, format!(r#"{{"version":{}}}"#, PROJECT_VERSION + 1)).map_err(|e| e.to_string())?;
            let error = load_project(&path).err().ok_or("Future version was accepted")?;
            assert!(error.contains("newer than supported version"));
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn unknown_fields_survive_save_and_load() -> Result<(), String> {
        let directory = test_directory()?;
        let path = directory.join("project.lorecraft");
        let result = (|| {
            let input = serde_json::json!({
                "version": 1,
                "future_project": {"settings": [1, 2]},
                "nodes": [{"id": 1, "kind": "TitlePage", "future_node": {"enabled": true}}],
                "characters": [{"id": 2}],
                "next_id": 3
            });
            fs::write(&path, input.to_string()).map_err(|e| e.to_string())?;
            let project = load_project(&path)?;
            assert!(project.characters[0].name.is_empty());
            save_project(&path, &project)?;
            let reloaded = load_project(&path)?;
            let output = serde_json::to_value(reloaded).map_err(|e| e.to_string())?;
            assert_eq!(output["future_project"], input["future_project"]);
            assert_eq!(output["nodes"][0]["future_node"], input["nodes"][0]["future_node"]);
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn project_save_preserves_previous_file_as_backup() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("project.lorecraft");
            let mut project = LoreCraftProject::new_empty("Original");
            save_project(&path, &project)?;
            let original = fs::read(&path).map_err(|e| e.to_string())?;
            project.project_name = "Updated".into();
            save_project(&path, &project)?;
            let backup = fs::read(sibling_path(&path, ".bak")?).map_err(|e| e.to_string())?;
            assert_eq!(backup, original);
            let saved = fs::read_to_string(&path).map_err(|e| e.to_string())?;
            let saved: LoreCraftProject = serde_json::from_str(&saved).map_err(|e| e.to_string())?;
            assert!(saved == project);
            assert!(!sibling_path(&path, ".tmp")?.exists());
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }
}
