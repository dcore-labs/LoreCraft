use crate::graph::{GraphNode, LoreCraftProject, NodeKind, OutputPort, PROJECT_VERSION};
use std::fs;
use std::io::{Cursor, Read, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// Maximum project file size: 50 MiB.
pub const MAX_PROJECT_FILE_BYTES: u64 = 50 * 1024 * 1024;

/// ZIP local file header magic bytes (`PK\x03\x04`).
const ZIP_MAGIC: [u8; 4] = [0x50, 0x4b, 0x03, 0x04];

/// Name of the project entry inside a ZIP bundle.
const ZIP_PROJECT_ENTRY: &str = "project.json";

/// Maximum number of entries accepted in a ZIP project bundle.
const MAX_ZIP_ENTRIES: usize = 256;

/// Snapshot of a project file content used to detect concurrent external modifications.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileStamp {
    len: u64,
    content_hash: u64,
}

fn content_hash(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Returns a content-based stamp for the file currently stored at `path`.
pub fn file_stamp(path: &Path) -> Result<FileStamp, String> {
    let bytes = fs::read(path).map_err(|e| format!("Project read failed: {e}"))?;
    Ok(FileStamp { len: bytes.len() as u64, content_hash: content_hash(&bytes) })
}

pub fn save_project(path: &Path, project: &LoreCraftProject) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(project).map_err(|e| format!("Serialization failed: {e}"))?;
    if json.len() as u64 > MAX_PROJECT_FILE_BYTES {
        return Err(format!("Project file exceeds the 50 MiB size limit ({} bytes). Split or reduce your project to continue.", json.len()));
    }
    atomic_write(path, &json)
}

/// Saves only when the file on disk still matches `expected`, refusing to overwrite external changes.
/// Existing ZIP bundles keep their embedded `assets/*` entries, refresh referenced material files
/// from disk, and only update `project.json`.
pub fn save_project_if_unchanged(path: &Path, project: &LoreCraftProject, expected: &FileStamp) -> Result<(), String> {
    let current = file_stamp(path)?;
    if current != *expected {
        return Err(format!(
            "Concurrent modification conflict: project file '{}' changed on disk since it was read; refusing to overwrite",
            path.display()
        ));
    }
    let existing = fs::read(path).map_err(|e| format!("Project read failed: {e}"))?;
    if is_zip_bundle(&existing) {
        let mut assets = read_zip_bundle_assets(&existing)?;
        merge_referenced_material_assets(path, project, &mut assets);
        save_project_bundle(path, project, &assets)
    } else {
        save_project(path, project)
    }
}

fn sibling_path(path: &Path, suffix: &str) -> Result<PathBuf, String> {
    let Some(name) = path.file_name() else {
        return Err("The project path has no file name".to_string());
    };
    let mut name = name.to_os_string();
    name.push(suffix);
    Ok(path.with_file_name(name))
}

fn create_temporary_sibling(path: &Path) -> Result<(PathBuf, fs::File), String> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    loop {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|duration| duration.as_nanos()).unwrap_or(0);
        let suffix = format!(".tmp-{}-{}-{}", std::process::id(), stamp, SEQUENCE.fetch_add(1, Ordering::Relaxed));
        let temporary = sibling_path(path, &suffix)?;
        match fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Temporary file creation failed: {error}")),
        }
    }
}

fn reject_symlink(path: &Path, label: &str) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(metadata) if metadata.file_type().is_symlink() => Err(format!("Refusing to overwrite {label} through symlink: {}", path.display())),
        Ok(_) => Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("Failed to inspect {label}: {error}")),
    }
}

fn atomic_write(path: &Path, data: &[u8]) -> Result<(), String> {
    let backup = sibling_path(path, ".bak")?;
    let (temporary, mut file) = create_temporary_sibling(path)?;
    let result = (|| {
        file.write_all(data).map_err(|e| format!("Temporary file write failed: {e}"))?;
        file.sync_all().map_err(|e| format!("Temporary file sync failed: {e}"))?;
        drop(file);
        if path.exists() {
            reject_symlink(&backup, "project backup")?;
            fs::copy(path, &backup).map_err(|e| format!("Project backup failed: {e}"))?;
        }
        fs::rename(&temporary, path).map_err(|e| format!("Project replacement failed: {e}"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

/// Adds or refreshes assets referenced by `project` material paths from disk, keeping existing
/// archive entries as a fallback when a referenced file cannot be read.
fn merge_referenced_material_assets(path: &Path, project: &LoreCraftProject, assets: &mut Vec<(String, Vec<u8>)>) {
    let Some(parent) = path.parent() else { return };
    let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else { return };
    if stem.is_empty() {
        return;
    }
    let assets_dir = parent.join(format!("{stem}_assets"));
    for node in &project.nodes {
        let Some(stored) = node.material_path.as_deref().map(str::trim).filter(|value| !value.is_empty()) else { continue };
        let stored_path = Path::new(stored);
        if stored_path.components().any(|component| matches!(component, Component::ParentDir)) {
            continue;
        }
        let candidate = if stored_path.is_absolute() { stored_path.to_path_buf() } else { parent.join(stored_path) };
        let relative = if let Ok(relative) = candidate.strip_prefix(&assets_dir) {
            relative.to_path_buf()
        } else {
            let (Ok(canonical_assets), Ok(canonical_candidate)) = (assets_dir.canonicalize(), candidate.canonicalize()) else { continue };
            let Ok(relative) = canonical_candidate.strip_prefix(&canonical_assets) else { continue };
            relative.to_path_buf()
        };
        if relative.as_os_str().is_empty() || relative.components().any(|component| !matches!(component, Component::Normal(_))) {
            continue;
        }
        let Ok(data) = fs::read(&candidate) else { continue };
        let relative_name = relative.to_string_lossy().replace('\\', "/");
        let Ok(entry_name) = normalize_asset_name(&format!("assets/{relative_name}")) else { continue };
        if let Some(existing) = assets.iter_mut().find(|(name, _)| *name == entry_name) {
            existing.1 = data;
        } else {
            assets.push((entry_name, data));
        }
    }
}

/// Saves a project as a ZIP bundle containing `project.json` and optional assets.
///
/// `project.json` is Deflate-compressed; assets are stored uncompressed under `assets/`.
/// Asset names are relative paths interpreted inside `assets/`; path traversal is rejected.
/// Saves a ZIP bundle only when the file on disk still matches `expected`, refusing to overwrite external changes.
pub fn save_project_bundle_if_unchanged(
    path: &Path,
    project: &LoreCraftProject,
    assets: &[(String, Vec<u8>)],
    expected: &FileStamp,
) -> Result<(), String> {
    let current = file_stamp(path)?;
    if current != *expected {
        return Err(format!(
            "Concurrent modification conflict: project file '{}' changed on disk since it was read; refusing to overwrite",
            path.display()
        ));
    }
    save_project_bundle(path, project, assets)
}

pub fn save_project_bundle(path: &Path, project: &LoreCraftProject, assets: &[(String, Vec<u8>)]) -> Result<(), String> {
    let json = serde_json::to_vec_pretty(project).map_err(|e| format!("Serialization failed: {e}"))?;
    let total_entries = assets.len().saturating_add(1);
    if total_entries > MAX_ZIP_ENTRIES {
        return Err(format!("Project bundle contains too many entries ({} > {} limit)", total_entries, MAX_ZIP_ENTRIES));
    }
    let total_uncompressed = assets.iter().fold(json.len() as u64, |total, (_, data)| total.saturating_add(data.len() as u64));
    if total_uncompressed > MAX_PROJECT_FILE_BYTES {
        return Err("Project bundle exceeds the 50 MiB size limit".to_string());
    }
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    let project_options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    writer.start_file(ZIP_PROJECT_ENTRY, project_options).map_err(|e| format!("Project bundle write failed: {e}"))?;
    writer.write_all(&json).map_err(|e| format!("Project bundle write failed: {e}"))?;
    let asset_options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
    for (name, data) in assets {
        let asset_name = normalize_asset_name(name)?;
        writer.start_file(asset_name, asset_options).map_err(|e| format!("Project bundle write failed: {e}"))?;
        writer.write_all(data).map_err(|e| format!("Project bundle write failed: {e}"))?;
    }
    let cursor = writer.finish().map_err(|e| format!("Project bundle write failed: {e}"))?;
    atomic_write(path, &cursor.into_inner())
}

fn normalize_asset_name(name: &str) -> Result<String, String> {
    if name.is_empty() {
        return Err("Asset name must not be empty".to_string());
    }
    validate_zip_entry_name(name)?;
    if name.contains('\\') {
        return Err(format!("Invalid asset path '{name}': backslashes are not allowed"));
    }
    if let Some(rest) = name.strip_prefix("assets/") {
        if rest.is_empty() {
            return Err(format!("Invalid asset path '{name}': missing file name"));
        }
        Ok(name.to_string())
    } else {
        Ok(format!("assets/{name}"))
    }
}

fn is_zip_bundle(bytes: &[u8]) -> bool {
    bytes.len() >= ZIP_MAGIC.len() && bytes[..ZIP_MAGIC.len()] == ZIP_MAGIC
}

fn read_zip_bundle_assets(bytes: &[u8]) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid .lorecraft bundle: {e}"))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(format!("Project bundle contains too many entries ({} > {} limit)", archive.len(), MAX_ZIP_ENTRIES));
    }
    let mut total_uncompressed: u64 = 0;
    let mut asset_entries: Vec<(usize, String)> = Vec::new();
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(|e| format!("Invalid .lorecraft bundle: {e}"))?;
        let name = entry.name().to_string();
        validate_zip_entry_name(&name)?;
        total_uncompressed = total_uncompressed.saturating_add(entry.size());
        if total_uncompressed > MAX_PROJECT_FILE_BYTES {
            return Err(format!(
                "Project bundle exceeds the 50 MiB size limit ({} uncompressed bytes). Split or reduce your project to continue.",
                total_uncompressed
            ));
        }
        if let Some(rest) = name.strip_prefix("assets/") {
            if rest.is_empty() || name.ends_with('/') || entry.is_dir() {
                continue;
            }
            if name.contains('\\') {
                return Err(format!("Invalid asset path '{name}': backslashes are not allowed"));
            }
            asset_entries.push((index, name));
        }
    }
    let mut assets = Vec::with_capacity(asset_entries.len());
    for (index, name) in asset_entries {
        let entry = archive.by_index(index).map_err(|e| format!("Invalid .lorecraft bundle: {e}"))?;
        let mut data = Vec::new();
        entry.take(MAX_PROJECT_FILE_BYTES + 1).read_to_end(&mut data).map_err(|e| format!("Project bundle read failed: {e}"))?;
        if data.len() as u64 > MAX_PROJECT_FILE_BYTES {
            return Err("Project bundle exceeds the 50 MiB size limit".to_string());
        }
        assets.push((name, data));
    }
    Ok(assets)
}

/// Safely extracts `assets/*` entries from a ZIP `.lorecraft` bundle into `target_assets_dir`.
/// Plain JSON files are ignored and return `Ok((0, Vec::new()))`.
/// Refuses zip-slip paths and symlink destinations; existing files with different bytes are
/// kept untouched and reported as warnings so opening the project can continue.
pub fn extract_zip_bundle_assets(project_path: &Path, target_assets_dir: &Path) -> Result<(usize, Vec<String>), String> {
    let bytes = fs::read(project_path).map_err(|e| format!("Project read failed: {e}"))?;
    if !is_zip_bundle(&bytes) {
        return Ok((0, Vec::new()));
    }
    let assets = read_zip_bundle_assets(&bytes)?;
    if assets.is_empty() {
        return Ok((0, Vec::new()));
    }
    reject_symlink(target_assets_dir, "assets directory")?;
    fs::create_dir_all(target_assets_dir).map_err(|e| format!("Assets directory creation failed: {e}"))?;
    let mut extracted = 0;
    let mut warnings = Vec::new();
    for (name, data) in assets {
        let Some(relative) = name.strip_prefix("assets/") else {
            continue;
        };
        let relative_path = Path::new(relative);
        for component in relative_path.components() {
            if !matches!(component, std::path::Component::Normal(_)) {
                return Err(format!("Invalid asset path '{name}'"));
            }
        }
        let destination = target_assets_dir.join(relative_path);
        let mut current = target_assets_dir.to_path_buf();
        if let Some(parent) = destination.parent().and_then(|parent| parent.strip_prefix(target_assets_dir).ok()) {
            for component in parent.components() {
                current.push(component);
                reject_symlink(&current, "assets directory")?;
            }
        }
        reject_symlink(&destination, "project asset")?;
        match fs::symlink_metadata(&destination) {
            Ok(metadata) if metadata.is_dir() => return Err(format!("Refusing to overwrite asset directory: {}", destination.display())),
            Ok(_) => {
                let existing = fs::read(&destination).map_err(|e| format!("Asset read failed: {e}"))?;
                if existing == data {
                    continue;
                }
                // Keep the local file, report a warning instead of aborting
                warnings.push(format!("{} (kept local file with different contents)", relative));
                continue;
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => return Err(format!("Failed to inspect asset destination: {error}")),
        }
        if let Some(parent) = destination.parent() {
            fs::create_dir_all(parent).map_err(|e| format!("Assets directory creation failed: {e}"))?;
        }
        fs::write(&destination, &data).map_err(|e| format!("Asset extraction failed: {e}"))?;
        extracted += 1;
    }
    Ok((extracted, warnings))
}

/// Rejects zip-slip style entry names: absolute paths, drive prefixes, and `..` components.
fn validate_zip_entry_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("Project bundle contains an entry with an empty name".to_string());
    }
    if name.starts_with('/') || name.starts_with('\\') {
        return Err(format!("Project bundle entry '{name}' is an absolute path"));
    }
    let bytes = name.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return Err(format!("Project bundle entry '{name}' has a drive prefix"));
    }
    if name.split(['/', '\\']).any(|component| component == "..") {
        return Err(format!("Project bundle entry '{name}' contains a path traversal component"));
    }
    Ok(())
}

fn extract_zip_project_text(bytes: &[u8]) -> Result<String, String> {
    let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| format!("Invalid .lorecraft bundle: {e}"))?;
    if archive.len() > MAX_ZIP_ENTRIES {
        return Err(format!("Project bundle contains too many entries ({} > {} limit)", archive.len(), MAX_ZIP_ENTRIES));
    }
    let mut total_uncompressed: u64 = 0;
    let mut project_entry: Option<usize> = None;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(|e| format!("Invalid .lorecraft bundle: {e}"))?;
        let name = entry.name().to_string();
        validate_zip_entry_name(&name)?;
        total_uncompressed = total_uncompressed.saturating_add(entry.size());
        if total_uncompressed > MAX_PROJECT_FILE_BYTES {
            return Err(format!(
                "Project bundle exceeds the 50 MiB size limit ({} uncompressed bytes). Split or reduce your project to continue.",
                total_uncompressed
            ));
        }
        if name == ZIP_PROJECT_ENTRY {
            project_entry = Some(index);
        }
    }
    let Some(index) = project_entry else {
        return Err(format!("Project bundle is missing '{ZIP_PROJECT_ENTRY}'"));
    };
    let entry = archive.by_index(index).map_err(|e| format!("Invalid .lorecraft bundle: {e}"))?;
    let mut raw = Vec::new();
    entry.take(MAX_PROJECT_FILE_BYTES + 1).read_to_end(&mut raw).map_err(|e| format!("Project bundle read failed: {e}"))?;
    if raw.len() as u64 > MAX_PROJECT_FILE_BYTES {
        return Err(format!(
            "Project bundle exceeds the 50 MiB size limit ({} uncompressed bytes). Split or reduce your project to continue.",
            raw.len()
        ));
    }
    String::from_utf8(raw).map_err(|e| format!("Project read failed: {e}"))
}

pub fn load_project(path: &Path) -> Result<LoreCraftProject, String> {
    let (text, _) = read_project_bytes(path)?;
    parse_project(&text)
}

fn read_project_bytes(path: &Path) -> Result<(String, FileStamp), String> {
    let metadata = fs::metadata(path).map_err(|e| format!("Project read failed: {e}"))?;
    let size = metadata.len();
    if size > MAX_PROJECT_FILE_BYTES {
        return Err(format!("Project file exceeds the 50 MiB size limit ({} bytes). Split or reduce your project to continue.", size));
    }
    let bytes = fs::read(path).map_err(|e| format!("Project read failed: {e}"))?;
    if bytes.len() as u64 > MAX_PROJECT_FILE_BYTES {
        return Err(format!("Project file exceeds the 50 MiB size limit ({} bytes). Split or reduce your project to continue.", bytes.len()));
    }
    let stamp = FileStamp { len: bytes.len() as u64, content_hash: content_hash(&bytes) };
    let text = if is_zip_bundle(&bytes) {
        extract_zip_project_text(&bytes)?
    } else {
        String::from_utf8(bytes).map_err(|e| format!("Project read failed: {e}"))?
    };
    Ok((text, stamp))
}

/// Read and migrate a project without repairing it, so validation can report the original issues.
pub fn read_project(path: &Path) -> Result<LoreCraftProject, String> {
    let (text, _) = read_project_bytes(path)?;
    decode_project(&text)
}

/// Read a project together with the content stamp of the exact bytes that were parsed.
pub fn read_project_with_stamp(path: &Path) -> Result<(LoreCraftProject, FileStamp), String> {
    let (text, stamp) = read_project_bytes(path)?;
    Ok((decode_project(&text)?, stamp))
}

pub(crate) fn parse_project(text: &str) -> Result<LoreCraftProject, String> {
    let mut project = decode_project(text)?;
    project.repair();
    for diagnostic in project.validate() {
        eprintln!("Project diagnostic: {diagnostic:?}");
    }
    Ok(project)
}

fn decode_project(text: &str) -> Result<LoreCraftProject, String> {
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
    Ok(project)
}

/// Replace an output file by renaming a fully written temporary file in the same directory.
pub fn write_output_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let (temporary, mut file) = loop {
        let suffix = format!(".tmp-{}-{}", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed));
        let temporary = sibling_path(path, &suffix)?;
        match fs::OpenOptions::new().write(true).create_new(true).open(&temporary) {
            Ok(file) => break (temporary, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(format!("Temporary output creation failed: {error}")),
        }
    };
    let result = (|| {
        file.write_all(data).map_err(|e| format!("Output write failed: {e}"))?;
        file.sync_all().map_err(|e| format!("Output sync failed: {e}"))?;
        drop(file);
        fs::rename(&temporary, path).map_err(|e| format!("Output replacement failed: {e}"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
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
        profile: Default::default(),
        variables: Vec::new(),
        script_text: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    fn test_directory() -> Result<PathBuf, String> {
        static SEQUENCE: AtomicU64 = AtomicU64::new(0);
        let unique = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e| e.to_string())?.as_nanos();
        let sequence = SEQUENCE.fetch_add(1, Ordering::Relaxed);
        let directory = std::env::temp_dir().join(format!("lorecraft-save-test-{}-{unique}-{sequence}", std::process::id()));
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

    #[test]
    fn rejects_oversized_project_file() -> Result<(), String> {
        let directory = test_directory()?;
        let path = directory.join("lorecraft.lorecraft");
        let result = (|| {
            let file = fs::File::create(&path).map_err(|e| e.to_string())?;
            file.set_len(MAX_PROJECT_FILE_BYTES + 1).map_err(|e| e.to_string())?;
            drop(file);
            let error = load_project(&path).err().ok_or("Oversized file was accepted")?;
            assert!(error.contains("50 MiB size limit"));
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[cfg(unix)]
    fn create_file_symlink(original: &Path, link: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(original, link)
    }

    #[cfg(windows)]
    fn create_file_symlink(original: &Path, link: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_file(original, link)
    }

    #[cfg(not(any(unix, windows)))]
    fn create_file_symlink(_original: &Path, _link: &Path) -> std::io::Result<()> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "symlinks unavailable"))
    }

    #[test]
    fn save_does_not_follow_preexisting_temp_symlink() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("project.lorecraft");
            let target = directory.join("outside-target.txt");
            fs::write(&target, b"do not touch").map_err(|e| e.to_string())?;
            let legacy_temp = sibling_path(&path, ".tmp")?;
            if create_file_symlink(&target, &legacy_temp).is_err() {
                return Ok(());
            }
            let project = LoreCraftProject::new_empty("Safe");
            save_project(&path, &project)?;
            assert_eq!(fs::read(&target).map_err(|e| e.to_string())?, b"do not touch");
            let saved = load_project(&path)?;
            assert_eq!(saved.project_name, "Safe");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn save_refuses_symlink_backup_destination() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("project.lorecraft");
            let mut project = LoreCraftProject::new_empty("Original");
            save_project(&path, &project)?;
            let target = directory.join("outside-target.txt");
            fs::write(&target, b"do not touch").map_err(|e| e.to_string())?;
            let backup = sibling_path(&path, ".bak")?;
            if create_file_symlink(&target, &backup).is_err() {
                return Ok(());
            }
            project.project_name = "Updated".into();
            let error = save_project(&path, &project).err().ok_or("Symlink backup was accepted")?;
            assert!(error.contains("symlink"), "unexpected error: {error}");
            assert_eq!(fs::read(&target).map_err(|e| e.to_string())?, b"do not touch");
            assert_eq!(load_project(&path)?.project_name, "Original");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn checked_save_rejects_external_change_after_read() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("project.lorecraft");
            let mut project = LoreCraftProject::new_empty("Original");
            save_project(&path, &project)?;
            let (mut loaded, stamp) = read_project_with_stamp(&path)?;
            loaded.project_name = "MCP Update".into();
            let mut external = LoreCraftProject::new_empty("External");
            external.project_name = "External Editor".into();
            save_project(&path, &external)?;
            let error = save_project_if_unchanged(&path, &loaded, &stamp).err().ok_or("External change was overwritten")?;
            assert!(error.contains("conflict") || error.contains("changed on disk"), "unexpected error: {error}");
            assert_eq!(load_project(&path)?.project_name, "External Editor");
            project.project_name = "Fresh Update".into();
            let (fresh, fresh_stamp) = read_project_with_stamp(&path)?;
            let mut fresh = fresh;
            fresh.project_name = "Merged Update".into();
            save_project_if_unchanged(&path, &fresh, &fresh_stamp)?;
            assert_eq!(load_project(&path)?.project_name, "Merged Update");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn zip_bundle_roundtrip_and_compatibility() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("bundle.lorecraft");
            let project = LoreCraftProject::new_empty("Bundle Project");
            let assets = vec![("assets/sound.wav".to_string(), b"RIFF-dummy-audio".to_vec())];
            save_project_bundle(&path, &project, &assets)?;

            // Verify load_project works with ZIP bundle
            let loaded = load_project(&path)?;
            assert_eq!(loaded.project_name, "Bundle Project");

            // Verify backwards compatibility with legacy plain JSON
            let legacy_path = directory.join("legacy.lorecraft");
            let legacy_json = serde_json::to_string_pretty(&project).map_err(|e| e.to_string())?;
            fs::write(&legacy_path, &legacy_json).map_err(|e| e.to_string())?;
            let legacy_loaded = load_project(&legacy_path)?;
            assert_eq!(legacy_loaded.project_name, "Bundle Project");

            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn save_bundle_rejects_oversized_asset_without_writing() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("oversized.lorecraft");
            let project = LoreCraftProject::new_empty("Oversized");
            let oversized = vec![0u8; (MAX_PROJECT_FILE_BYTES as usize).saturating_add(1)];
            let assets = vec![("assets/big.bin".to_string(), oversized)];
            let error = save_project_bundle(&path, &project, &assets).err().ok_or("Oversized bundle was accepted")?;
            assert!(error.contains("50 MiB size limit"), "unexpected error: {error}");
            assert!(!path.exists(), "oversized bundle must not be written");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn zip_bundle_rejects_zip_slip() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("evil.lorecraft");
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            writer.start_file("../evil.txt", SimpleFileOptions::default()).map_err(|e| e.to_string())?;
            writer.write_all(b"bad").map_err(|e| e.to_string())?;
            let cursor = writer.finish().map_err(|e| e.to_string())?;
            fs::write(&path, cursor.into_inner()).map_err(|e| e.to_string())?;

            let error = load_project(&path).err().ok_or("Zip slip was accepted")?;
            assert!(error.contains("path traversal") || error.contains("Invalid"), "unexpected error: {error}");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn checked_save_preserves_zip_bundle_assets() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("bundle.lorecraft");
            let project = LoreCraftProject::new_empty("Bundle Project");
            let assets = vec![("assets/cover.png".to_string(), b"png-bytes".to_vec())];
            save_project_bundle(&path, &project, &assets)?;

            let (mut loaded, stamp) = read_project_with_stamp(&path)?;
            loaded.project_name = "Updated Bundle".into();
            save_project_if_unchanged(&path, &loaded, &stamp)?;

            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            assert!(is_zip_bundle(&bytes), "existing ZIP bundle must remain a ZIP bundle");
            assert!(bytes.windows(b"assets/cover.png".len()).any(|window| window == b"assets/cover.png"));
            assert_eq!(load_project(&path)?.project_name, "Updated Bundle");

            let extracted = directory.join("bundle_assets");
            let (count, warnings) = extract_zip_bundle_assets(&path, &extracted)?;
            assert_eq!(count, 1);
            assert!(warnings.is_empty());
            assert_eq!(fs::read(extracted.join("cover.png")).map_err(|e| e.to_string())?, b"png-bytes");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn extract_zip_bundle_assets_keeps_modified_local_file_with_warning() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("bundle.lorecraft");
            let project = LoreCraftProject::new_empty("Bundle Project");
            let assets = vec![("assets/cover.png".to_string(), b"archived".to_vec())];
            save_project_bundle(&path, &project, &assets)?;
            let target = directory.join("bundle_assets");
            fs::create_dir_all(&target).map_err(|e| e.to_string())?;
            fs::write(target.join("cover.png"), b"local").map_err(|e| e.to_string())?;

            let (count, warnings) = extract_zip_bundle_assets(&path, &target)?;
            assert_eq!(count, 0);
            assert_eq!(warnings.len(), 1);
            assert!(warnings[0].contains("kept local file"));
            assert_eq!(fs::read(target.join("cover.png")).map_err(|e| e.to_string())?, b"local");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn save_bundle_refreshes_referenced_materials_from_disk() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("bundle.lorecraft");
            let mut project = LoreCraftProject::new_empty("Material Test");
            let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
            let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();
            let initial_asset = b"initial-asset-bytes";
            // Use bundle_assets/cover.png so merge_referenced_material_assets can locate and replace it
            project.node_mut(material).unwrap().material_path = Some("bundle_assets/cover.png".to_string());
            save_project_bundle(&path, &project, &[("assets/cover.png".to_string(), initial_asset.to_vec())])?;

            let disk_assets_dir = directory.join("bundle_assets");
            fs::create_dir_all(&disk_assets_dir).unwrap();
            let new_asset_data = b"new-asset-bytes-from-disk";
            fs::write(disk_assets_dir.join("cover.png"), new_asset_data).unwrap();

            let (mut loaded, stamp) = read_project_with_stamp(&path)?;
            loaded.project_name = "Refreshed Materials".into();
            save_project_if_unchanged(&path, &loaded, &stamp)?;

            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            assert!(is_zip_bundle(&bytes));
            let mut archive = ZipArchive::new(Cursor::new(bytes)).map_err(|e| e.to_string())?;
            let mut found_new = false;
            for i in 0..archive.len() {
                let entry = archive.by_index(i).map_err(|e| e.to_string())?;
                if entry.name().ends_with("cover.png") {
                    let mut data = Vec::new();
                    entry.take(MAX_PROJECT_FILE_BYTES + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
                    if data == new_asset_data {
                        found_new = true;
                    }
                }
            }
            assert!(found_new, "saved ZIP must contain new asset from disk");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn project_save_checks_json_size_before_atomic_write() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("oversized.lorecraft");
            let project = LoreCraftProject::new_empty("Oversized");
            let mut big_project = project.clone();
            big_project.project_name = "x".repeat((MAX_PROJECT_FILE_BYTES as usize) + 1);
            let error = save_project(&path, &big_project).err().ok_or("Oversized project save was accepted")?;
            assert!(error.contains("50 MiB size limit"), "unexpected error: {error}");
            assert!(!path.exists(), "oversized project file must not be written");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }

    #[test]
    fn zip_bundle_rejects_oversized_entry() -> Result<(), String> {
        let directory = test_directory()?;
        let result = (|| {
            let path = directory.join("bomb.lorecraft");
            let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
            writer.start_file(ZIP_PROJECT_ENTRY, SimpleFileOptions::default()).map_err(|e| e.to_string())?;
            // Write more than MAX_PROJECT_FILE_BYTES
            let chunk = vec![b' '; 1024 * 1024];
            for _ in 0..(MAX_PROJECT_FILE_BYTES / (1024 * 1024) + 1) {
                writer.write_all(&chunk).map_err(|e| e.to_string())?;
            }
            let cursor = writer.finish().map_err(|e| e.to_string())?;
            fs::write(&path, cursor.into_inner()).map_err(|e| e.to_string())?;

            let error = load_project(&path).err().ok_or("Oversized zip entry was accepted")?;
            assert!(error.contains("size limit"), "unexpected error: {error}");
            Ok(())
        })();
        let _ = fs::remove_dir_all(directory);
        result
    }
}
