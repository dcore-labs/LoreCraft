use lorecraft_core::graph::{LoreCraftProject, MaterialKind};
pub use lorecraft_core::storage::*;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::time::SystemTime;

/// Snapshot of a project file's size and modification time on disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub len: u64,
    pub modified: Option<SystemTime>,
}

/// Captures the current on-disk metadata for `path`.
pub fn file_stamp(path: &Path) -> Option<FileStamp> {
    let metadata = fs::metadata(path).ok()?;
    Some(FileStamp { len: metadata.len(), modified: metadata.modified().ok() })
}

/// Returns whether the file at `path` differs from the saved stamp.
/// A missing or unreadable file is treated as changed.
pub fn file_changed_on_disk(path: &Path, saved: &FileStamp) -> bool {
    match fs::metadata(path) {
        Ok(metadata) => metadata.len() != saved.len || metadata.modified().ok() != saved.modified,
        Err(_) => true,
    }
}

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

pub struct MaterialFileFilter {
    pub label: &'static str,
    pub extensions: &'static [&'static str],
}

/// Returns file-dialog filters ordered so the selected material kind is first.
pub fn material_file_filters(kind: MaterialKind) -> Vec<MaterialFileFilter> {
    const IMAGES: MaterialFileFilter = MaterialFileFilter { label: "Images", extensions: &["png", "jpg", "jpeg", "webp", "bmp", "gif"] };
    const AUDIO: MaterialFileFilter = MaterialFileFilter { label: "Audio", extensions: &["wav", "mp3", "ogg", "flac", "m4a"] };
    const ALL: MaterialFileFilter = MaterialFileFilter { label: "All files", extensions: &["*"] };
    match kind {
        MaterialKind::Audio => vec![AUDIO, IMAGES, ALL],
        MaterialKind::Image | MaterialKind::Storyboard => vec![IMAGES, AUDIO, ALL],
        MaterialKind::Other => vec![ALL, IMAGES, AUDIO],
    }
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

/// Directory that stores material files copied into a saved project.
pub fn project_assets_dir(project_path: &Path) -> Option<PathBuf> {
    let parent = project_path.parent()?;
    let stem = project_path.file_stem()?.to_str()?;
    if stem.is_empty() {
        return None;
    }
    Some(parent.join(format!("{stem}_assets")))
}

fn unique_destination(directory: &Path, file_name: &std::ffi::OsStr) -> PathBuf {
    let candidate = directory.join(file_name);
    if !candidate.exists() {
        return candidate;
    }
    let path = Path::new(file_name);
    let stem = path.file_stem().and_then(|value| value.to_str()).unwrap_or("material");
    let extension = path.extension().and_then(|value| value.to_str());
    for index in 1..10_000 {
        let name = match extension {
            Some(extension) if !extension.is_empty() => format!("{stem}_{index}.{extension}"),
            _ => format!("{stem}_{index}"),
        };
        let candidate = directory.join(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    directory.join(format!("{stem}_copy"))
}

/// Copies a material file into `<project_dir>/<project_stem>_assets/`
/// without overwriting an existing file and returns a relative path.
pub fn copy_material_into_project(project_path: &Path, source: &Path) -> Result<String, String> {
    let directory = project_assets_dir(project_path).ok_or_else(|| "Project path has no assets directory".to_string())?;
    let file_name = source.file_name().ok_or_else(|| "Selected material has no file name".to_string())?;
    fs::create_dir_all(&directory).map_err(|error| format!("Failed to create assets directory: {error}"))?;
    let destination = unique_destination(&directory, file_name);
    fs::copy(source, &destination).map_err(|error| format!("Failed to copy material file: {error}"))?;
    let directory_name = directory.file_name().ok_or_else(|| "Assets directory has no name".to_string())?.to_string_lossy();
    let file_name = destination.file_name().ok_or_else(|| "Material destination has no file name".to_string())?.to_string_lossy();
    Ok(format!("{directory_name}/{file_name}"))
}

/// Converts any stored material path into a clean project-relative path for saving.
/// Absolute paths inside the project folder are rebased; external absolute paths are copied
/// into `<project_stem>_assets/`. Returns `None` only when the path is empty or cannot be copied.
pub fn relative_material_path(project_path: &Path, stored_path: &str) -> Option<String> {
    let trimmed = stored_path.trim();
    if trimmed.is_empty() {
        return None;
    }
    let path = Path::new(trimmed);
    if path.is_relative() {
        return Some(trimmed.replace('\\', "/"));
    }
    if let Some(parent) = project_path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        if let Ok(relative) = path.strip_prefix(parent) {
            if let Some(relative) = relative.to_str() {
                return Some(relative.replace('\\', "/"));
            }
        }
    }
    copy_material_into_project(project_path, path).ok()
}

/// Resolves a stored material path inside the project's `<stem>_assets/` directory.
/// Rejects absolute paths outside the assets folder, `..` traversal, and symlink escapes when canonicalization is possible.
pub fn resolve_material_asset_path(project_path: &Path, stored_path: &str) -> Result<PathBuf, String> {
    let assets_dir = project_assets_dir(project_path).ok_or_else(|| "Project path has no assets directory".to_string())?;
    let trimmed = stored_path.trim();
    if trimmed.is_empty() {
        return Err("Material path is empty".to_string());
    }
    let stored = Path::new(trimmed);
    for component in stored.components() {
        if matches!(component, Component::ParentDir) {
            return Err(format!("Material path escapes the project assets directory: {trimmed}"));
        }
    }
    let candidate = if stored.is_absolute() {
        stored.to_path_buf()
    } else {
        let parent = project_path.parent().unwrap_or_else(|| Path::new(""));
        parent.join(stored)
    };
    if !candidate.starts_with(&assets_dir) {
        return Err(format!("Material path escapes the project assets directory: {trimmed}"));
    }
    if let Ok(canonical_assets) = assets_dir.canonicalize() {
        if let Ok(canonical_candidate) = candidate.canonicalize() {
            if !canonical_candidate.starts_with(&canonical_assets) {
                return Err(format!("Material path escapes the project assets directory: {trimmed}"));
            }
            return Ok(canonical_candidate);
        }
    }
    Ok(candidate)
}

/// Resolves a stored material path against the project directory when needed.
pub fn resolve_material_path(project_path: Option<&Path>, stored_path: &str) -> PathBuf {
    let path = Path::new(stored_path);
    if path.is_absolute() {
        return path.to_path_buf();
    }
    match project_path.and_then(Path::parent) {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(path),
        _ => path.to_path_buf(),
    }
}

/// Opens a material file with the platform's default application.
pub fn open_path_externally(path: &Path) -> Result<(), String> {
    let status = if cfg!(target_os = "windows") {
        std::process::Command::new("cmd").args(["/C", "start", "", &path.to_string_lossy()]).status()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(path).status()
    } else {
        std::process::Command::new("xdg-open").arg(path).status()
    };
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("Failed to open material file".to_string()),
        Err(error) => Err(format!("Failed to open material file: {error}")),
    }
}

#[cfg(test)]
mod asset_tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(name: &str) -> PathBuf {
        let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map(|value| value.as_nanos()).unwrap_or(0);
        let directory = std::env::temp_dir().join(format!("lorecraft_{name}_{}_{}", std::process::id(), stamp));
        fs::create_dir_all(&directory).unwrap();
        directory
    }

    #[test]
    fn material_file_filters_put_selected_kind_first() {
        let labels = |kind| material_file_filters(kind).into_iter().map(|filter| filter.label).collect::<Vec<_>>();
        assert_eq!(labels(MaterialKind::Audio), vec!["Audio", "Images", "All files"]);
        assert_eq!(labels(MaterialKind::Image), vec!["Images", "Audio", "All files"]);
        assert_eq!(labels(MaterialKind::Storyboard), vec!["Images", "Audio", "All files"]);
        assert_eq!(labels(MaterialKind::Other), vec!["All files", "Images", "Audio"]);
    }

    #[test]
    fn copies_material_into_project_assets_without_overwriting() {
        let root = temp_dir("assets");
        let project_path = root.join("Example.lorecraft");
        let source_a = root.join("a").join("cover.png");
        let source_b = root.join("b").join("cover.png");
        fs::create_dir_all(source_a.parent().unwrap()).unwrap();
        fs::create_dir_all(source_b.parent().unwrap()).unwrap();
        fs::write(&source_a, b"first").unwrap();
        fs::write(&source_b, b"second").unwrap();
        let first = copy_material_into_project(&project_path, &source_a).unwrap();
        let second = copy_material_into_project(&project_path, &source_b).unwrap();
        assert_eq!(first, "Example_assets/cover.png");
        assert_eq!(second, "Example_assets/cover_1.png");
        let assets = project_assets_dir(&project_path).unwrap();
        assert_eq!(fs::read(assets.join("cover.png")).unwrap(), b"first");
        assert_eq!(fs::read(assets.join("cover_1.png")).unwrap(), b"second");
        assert_eq!(resolve_material_path(Some(&project_path), &first), assets.join("cover.png"));
        let absolute = root.join("external.png");
        assert_eq!(resolve_material_path(Some(&project_path), &absolute.to_string_lossy()), absolute);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn relative_material_path_never_leaks_absolute_paths() {
        let root = temp_dir("relative");
        let project_path = root.join("Story.lorecraft");
        let source = root.join("art").join("cover.png");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, b"image").unwrap();
        let relative = relative_material_path(&project_path, &source.to_string_lossy()).unwrap();
        assert!(!Path::new(&relative).is_absolute());
        assert_eq!(relative, "art/cover.png");
        assert_eq!(relative_material_path(&project_path, "Story_assets/cover.png").as_deref(), Some("Story_assets/cover.png"));
        let assets_file = project_assets_dir(&project_path).unwrap().join("cover.png");
        let inside = relative_material_path(&project_path, &assets_file.to_string_lossy()).unwrap();
        assert_eq!(inside, "Story_assets/cover.png");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn material_asset_path_accepts_relative_paths_inside_assets() {
        let root = temp_dir("asset_boundary_valid");
        let project_path = root.join("Story.lorecraft");
        let assets = project_assets_dir(&project_path).unwrap();
        fs::create_dir_all(&assets).unwrap();
        let file = assets.join("cover.png");
        fs::write(&file, b"image").unwrap();
        let resolved = resolve_material_asset_path(&project_path, "Story_assets/cover.png").unwrap();
        assert_eq!(resolved, file.canonicalize().unwrap());
        let nested = assets.join("nested");
        fs::create_dir_all(&nested).unwrap();
        let nested_file = nested.join("page.png");
        fs::write(&nested_file, b"page").unwrap();
        let resolved = resolve_material_asset_path(&project_path, "Story_assets/nested/page.png").unwrap();
        assert_eq!(resolved, nested_file.canonicalize().unwrap());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn material_asset_path_rejects_traversal_escapes() {
        let root = temp_dir("asset_boundary_invalid");
        let project_path = root.join("Story.lorecraft");
        let result = resolve_material_asset_path(&project_path, "../../etc/passwd");
        assert!(result.is_err());
        let error = result.err().unwrap();
        assert!(error.contains("escapes"));
        assert!(resolve_material_asset_path(&project_path, "Other_assets/cover.png").is_err());
        assert!(resolve_material_asset_path(&project_path, "Story_assets/../Other_assets/cover.png").is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_stamp_detects_unchanged_file() {
        let root = temp_dir("stamp_unchanged");
        let path = root.join("project.lorecraft");
        fs::write(&path, b"content").unwrap();
        let stamp = file_stamp(&path).unwrap();
        assert!(!file_changed_on_disk(&path, &stamp));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_stamp_detects_length_change() {
        let root = temp_dir("stamp_length");
        let path = root.join("project.lorecraft");
        fs::write(&path, b"content").unwrap();
        let stamp = file_stamp(&path).unwrap();
        fs::write(&path, b"longer content").unwrap();
        assert!(file_changed_on_disk(&path, &stamp));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_stamp_detects_timestamp_change() {
        let root = temp_dir("stamp_time");
        let path = root.join("project.lorecraft");
        fs::write(&path, b"content").unwrap();
        let mut stamp = file_stamp(&path).unwrap();
        stamp.modified = Some(UNIX_EPOCH);
        assert!(file_changed_on_disk(&path, &stamp));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn file_stamp_treats_missing_file_as_changed() {
        let root = temp_dir("stamp_missing");
        let path = root.join("missing.lorecraft");
        let stamp = FileStamp { len: 0, modified: None };
        assert!(file_changed_on_disk(&path, &stamp));
        fs::remove_dir_all(root).unwrap();
    }
}
