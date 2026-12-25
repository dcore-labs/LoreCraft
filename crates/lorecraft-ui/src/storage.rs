use lorecraft_core::graph::{LoreCraftProject, MaterialKind};
pub use lorecraft_core::storage::*;
use std::ffi::OsStr;
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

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

pub fn sanitize_filename(name: &str) -> String {
    let mut result = String::new();
    let mut pending_separator: Option<char> = None;

    for ch in name.chars() {
        let is_forbidden = matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|');
        if is_forbidden || ch.is_control() {
            pending_separator = Some('-');
        } else if ch.is_whitespace() {
            pending_separator.get_or_insert(' ');
        } else {
            if let Some(separator) = pending_separator.take() {
                if !result.is_empty() {
                    result.push(separator);
                }
            }
            result.push(ch);
        }
    }

    let trimmed = result.trim_matches(|c: char| c.is_whitespace() || c == '-' || c == '.');
    if trimmed.is_empty() {
        "untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn pick_new_project_path(suggested_name: &str) -> Option<PathBuf> {
    let safe = sanitize_filename(suggested_name);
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
    const AUDIO: MaterialFileFilter = MaterialFileFilter { label: "Audio", extensions: &["wav", "mp3", "ogg", "flac"] };
    const ALL: MaterialFileFilter = MaterialFileFilter { label: "All files", extensions: &["*"] };
    match kind {
        MaterialKind::Audio => vec![AUDIO, IMAGES, ALL],
        MaterialKind::Image | MaterialKind::Storyboard => vec![IMAGES, AUDIO, ALL],
        MaterialKind::Other => vec![ALL, IMAGES, AUDIO],
    }
}

const RECENT_FILE: &str = "lorecraft_recent.json";

fn hash_path(value: &str) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in value.as_bytes() {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn canonical_path_key(path: &Path) -> String {
    let resolved = path.canonicalize().unwrap_or_else(|_| {
        if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir().map(|cwd| cwd.join(path)).unwrap_or_else(|_| path.to_path_buf())
        }
    });
    resolved.to_string_lossy().into_owned()
}

fn autosave_slot_name(source_path: Option<&Path>) -> String {
    match source_path {
        Some(path) => format!("autosave-{:016x}.lorecraft", hash_path(&canonical_path_key(path))),
        None => "autosave-unsaved.lorecraft".to_string(),
    }
}

fn autosave_sidecar_path(project_path: &Path) -> PathBuf {
    let name = project_path.file_name().map(|value| value.to_string_lossy().into_owned()).unwrap_or_default();
    let base = name.strip_suffix(".bak").unwrap_or(&name);
    let base = base.strip_suffix(".lorecraft").unwrap_or(base);
    project_path.with_file_name(format!("{base}.path"))
}

fn resolve_app_data_dir(local_appdata: Option<&OsStr>, xdg_data_home: Option<&OsStr>, home: Option<&OsStr>, temp_dir: &Path) -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        let _ = (xdg_data_home, home);
        if let Some(base) = local_appdata.filter(|value| !value.is_empty()) {
            return PathBuf::from(base).join("LoreCraft");
        }
    }
    #[cfg(target_os = "macos")]
    {
        let _ = (local_appdata, xdg_data_home);
        if let Some(base) = home.filter(|value| !value.is_empty()) {
            return PathBuf::from(base).join("Library").join("Application Support").join("LoreCraft");
        }
    }
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    {
        let _ = (local_appdata, home);
        if let Some(base) = xdg_data_home.filter(|value| !value.is_empty()) {
            return PathBuf::from(base).join("lorecraft");
        }
        if let Some(base) = home.filter(|value| !value.is_empty()) {
            return PathBuf::from(base).join(".local").join("share").join("lorecraft");
        }
    }
    temp_dir.join("lorecraft")
}

/// Returns the dedicated user data directory for LoreCraft configuration and drafts.
pub fn app_data_dir() -> PathBuf {
    let local_appdata = std::env::var_os("LOCALAPPDATA");
    let xdg_data_home = std::env::var_os("XDG_DATA_HOME");
    let home = std::env::var_os("HOME").or_else(|| std::env::var_os("USERPROFILE"));
    resolve_app_data_dir(local_appdata.as_deref(), xdg_data_home.as_deref(), home.as_deref(), &std::env::temp_dir())
}

/// Returns the dedicated user data directory used for autosave drafts.
pub fn autosave_dir() -> PathBuf {
    app_data_dir().join("autosave")
}

/// Resolves a user-level config file path inside the application data directory.
pub fn user_config_path(file_name: &str) -> PathBuf {
    app_data_dir().join(file_name)
}

fn read_with_legacy_migration(target: &Path, legacy: &Path) -> Option<String> {
    if let Ok(text) = fs::read_to_string(target) {
        return Some(text);
    }
    let text = fs::read_to_string(legacy).ok()?;
    if let Some(parent) = target.parent() {
        if fs::create_dir_all(parent).is_ok() && fs::write(target, &text).is_ok() {
            let _ = fs::remove_file(legacy);
        }
    }
    Some(text)
}

/// Reads a user-level config file, migrating a legacy copy from the current directory once.
pub(crate) fn load_user_file(file_name: &str) -> Option<String> {
    let target = user_config_path(file_name);
    let legacy = PathBuf::from(file_name);
    read_with_legacy_migration(&target, &legacy)
}

/// Writes a user-level config file inside the application data directory.
pub(crate) fn save_user_file(file_name: &str, contents: &str) {
    let target = user_config_path(file_name);
    if let Some(parent) = target.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let _ = fs::write(target, contents);
}

fn write_atomic(path: &Path, data: &[u8]) -> Result<(), String> {
    static SEQUENCE: AtomicU64 = AtomicU64::new(0);
    let Some(name) = path.file_name() else {
        return Err("Autosave path has no file name".to_string());
    };
    let mut temp_name = name.to_os_string();
    temp_name.push(format!(".tmp-{}-{}", std::process::id(), SEQUENCE.fetch_add(1, Ordering::Relaxed)));
    let temporary = path.with_file_name(temp_name);
    let mut backup_name = name.to_os_string();
    backup_name.push(".bak");
    let backup = path.with_file_name(backup_name);
    let result = (|| {
        let mut file = fs::OpenOptions::new().write(true).create_new(true).open(&temporary).map_err(|e| format!("Autosave write failed: {e}"))?;
        file.write_all(data).map_err(|e| format!("Autosave write failed: {e}"))?;
        file.sync_all().map_err(|e| format!("Autosave sync failed: {e}"))?;
        drop(file);
        if path.exists() {
            if backup.exists() {
                fs::remove_file(&backup).map_err(|e| format!("Backup cleanup failed: {e}"))?;
            }
            fs::rename(path, &backup).map_err(|e| format!("Autosave backup failed: {e}"))?;
        }
        if let Err(error) = fs::rename(&temporary, path) {
            if backup.exists() {
                let _ = fs::rename(&backup, path);
            }
            return Err(format!("Autosave replacement failed: {error}"));
        }
        let _ = fs::remove_file(&backup);
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

fn write_autosave_in(directory: &Path, project: &LoreCraftProject, source_path: Option<&Path>) -> Result<(), String> {
    fs::create_dir_all(directory).map_err(|e| format!("Autosave directory creation failed: {e}"))?;
    let json = serde_json::to_vec_pretty(project).map_err(|e| format!("Serialization failed: {e}"))?;
    let path = directory.join(autosave_slot_name(source_path));
    write_atomic(&path, &json)?;
    let sidecar = autosave_sidecar_path(&path);
    if let Some(source_path) = source_path {
        write_atomic(&sidecar, source_path.to_string_lossy().as_bytes()).map_err(|e| format!("Autosave path write failed: {e}"))?;
    } else {
        let _ = fs::remove_file(&sidecar);
    }
    Ok(())
}

fn find_latest_autosave_in(directory: &Path) -> Option<PathBuf> {
    let mut candidates: Vec<(SystemTime, PathBuf)> = Vec::new();
    let entries = fs::read_dir(directory).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|value| value.to_str()) else {
            continue;
        };
        if !(name.ends_with(".lorecraft") || name.ends_with(".lorecraft.bak")) || !path.is_file() {
            continue;
        }
        let modified = entry.metadata().and_then(|metadata| metadata.modified()).unwrap_or(UNIX_EPOCH);
        candidates.push((modified, path));
    }
    candidates.sort_by(|left, right| right.0.cmp(&left.0).then_with(|| right.1.cmp(&left.1)));
    candidates.first().map(|(_, path)| path.clone())
}

fn autosave_exists_in(directory: &Path) -> bool {
    find_latest_autosave_in(directory).is_some()
}

fn remove_autosave_in(directory: &Path, source_path: Option<&Path>) {
    let slot = directory.join(autosave_slot_name(source_path));
    let sidecar = autosave_sidecar_path(&slot);
    let mut targets = vec![slot.clone(), sidecar.clone()];
    for path in [slot, sidecar] {
        if let Some(name) = path.file_name().and_then(|value| value.to_str()) {
            targets.push(path.with_file_name(format!("{name}.bak")));
        }
    }
    for target in targets {
        let _ = fs::remove_file(target);
    }
}

fn load_autosave_source_path_in(directory: &Path) -> Option<PathBuf> {
    let project_path = find_latest_autosave_in(directory)?;
    let sidecar = autosave_sidecar_path(&project_path);
    let path = fs::read_to_string(sidecar).ok()?;
    let path = path.trim();
    (!path.is_empty()).then(|| PathBuf::from(path))
}

fn load_autosave_in(directory: &Path) -> Result<LoreCraftProject, String> {
    let path = find_latest_autosave_in(directory).ok_or_else(|| "No autosave draft found".to_string())?;
    load_project(&path)
}

pub fn write_autosave(project: &LoreCraftProject, source_path: Option<&Path>) -> Result<(), String> {
    write_autosave_in(&autosave_dir(), project, source_path)
}

pub fn autosave_exists() -> bool {
    autosave_exists_in(&autosave_dir())
}

pub fn remove_autosave(source_path: Option<&Path>) {
    remove_autosave_in(&autosave_dir(), source_path);
}

pub fn load_autosave_source_path() -> Option<PathBuf> {
    load_autosave_source_path_in(&autosave_dir())
}

pub fn load_autosave() -> Result<LoreCraftProject, String> {
    load_autosave_in(&autosave_dir())
}

pub fn autosave_info() -> Option<(String, usize)> {
    let project = load_autosave().ok()?;
    let name = if project.project_name.trim().is_empty() { "tab.untitled".to_string() } else { project.project_name };
    Some((name, project.nodes.len()))
}

pub fn load_recent() -> Vec<PathBuf> {
    let Some(text) = load_user_file(RECENT_FILE) else {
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
        save_user_file(RECENT_FILE, &json);
    }
}

pub fn clear_recent() {
    save_user_file(RECENT_FILE, "[]");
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

fn free_destination_candidate(candidate: &Path) -> Result<Option<PathBuf>, String> {
    match fs::symlink_metadata(candidate) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(Some(candidate.to_path_buf())),
        Err(error) => Err(format!("Failed to inspect material destination: {error}")),
        Ok(metadata) if metadata.file_type().is_symlink() => {
            Err(format!("Refusing to copy material to symlink destination: {}", candidate.display()))
        }
        Ok(_) => Ok(None),
    }
}

fn unique_destination(directory: &Path, file_name: &std::ffi::OsStr) -> Result<PathBuf, String> {
    let candidate = directory.join(file_name);
    if let Some(candidate) = free_destination_candidate(&candidate)? {
        return Ok(candidate);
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
        if let Some(candidate) = free_destination_candidate(&candidate)? {
            return Ok(candidate);
        }
    }
    let fallback = directory.join(format!("{stem}_copy"));
    free_destination_candidate(&fallback)?.ok_or_else(|| format!("Material destination already exists: {}", fallback.display()))
}

/// Copies a material file into `<project_dir>/<project_stem>_assets/`
/// without overwriting an existing file and returns a relative path.
pub fn copy_material_into_project(project_path: &Path, source: &Path) -> Result<String, String> {
    let directory = project_assets_dir(project_path).ok_or_else(|| "Project path has no assets directory".to_string())?;
    let file_name = source.file_name().ok_or_else(|| "Selected material has no file name".to_string())?;
    fs::create_dir_all(&directory).map_err(|error| format!("Failed to create assets directory: {error}"))?;
    let destination = unique_destination(&directory, file_name)?;
    let mut source_file = fs::File::open(source).map_err(|error| format!("Failed to open material file: {error}"))?;
    let mut destination_file = fs::OpenOptions::new().write(true).create_new(true).open(&destination).map_err(|error| {
        if error.kind() == std::io::ErrorKind::AlreadyExists {
            format!("Material destination already exists: {}", destination.display())
        } else {
            format!("Failed to create material destination: {error}")
        }
    })?;
    let result = std::io::copy(&mut source_file, &mut destination_file).map_err(|error| format!("Failed to copy material file: {error}"));
    drop(destination_file);
    if result.is_err() {
        let _ = fs::remove_file(&destination);
    }
    result?;
    let directory_name = directory.file_name().ok_or_else(|| "Assets directory has no name".to_string())?.to_string_lossy();
    let file_name = destination.file_name().ok_or_else(|| "Material destination has no file name".to_string())?.to_string_lossy();
    Ok(format!("{directory_name}/{file_name}"))
}

/// Converts any stored material path into a clean project-relative path for saving.
/// Absolute paths inside the project folder are rebased; external absolute paths are copied
/// into `<project_stem>_assets/`. Returns `Ok(None)` only when the path is empty and
/// `Err` when an external material cannot be copied, so callers can preserve the original path.
pub fn relative_material_path(project_path: &Path, stored_path: &str) -> Result<Option<String>, String> {
    let trimmed = stored_path.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    let path = Path::new(trimmed);
    if path.is_relative() {
        return Ok(Some(trimmed.replace('\\', "/")));
    }
    if let Some(parent) = project_path.parent().filter(|parent| !parent.as_os_str().is_empty()) {
        if let Ok(relative) = path.strip_prefix(parent) {
            if let Some(relative) = relative.to_str() {
                return Ok(Some(relative.replace('\\', "/")));
            }
        }
    }
    copy_material_into_project(project_path, path).map(Some)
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

const ALLOWED_EXTERNAL_EXTENSIONS: &[&str] = &[
    // Images
    "png", "jpg", "jpeg", "webp", "bmp", "gif", // Audio
    "wav", "mp3", "ogg", "flac",
];

pub fn is_safe_external_extension(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    let lower = ext.to_lowercase();
    ALLOWED_EXTERNAL_EXTENSIONS.contains(&lower.as_str())
}

/// Builds the platform opener command with the path as a direct argument, never via a shell.
fn external_open_command(path: &Path) -> std::process::Command {
    let program = if cfg!(target_os = "windows") {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let mut command = std::process::Command::new(program);
    command.arg(path);
    command
}

/// Opens a material file with the platform's default application after validating the extension and avoiding shell injection.
pub fn open_path_externally(path: &Path) -> Result<(), String> {
    if !is_safe_external_extension(path) {
        return Err(format!("Refusing to open file with disallowed extension: {}", path.extension().and_then(|e| e.to_str()).unwrap_or("(none)")));
    }
    let status = external_open_command(path).status();
    match status {
        Ok(status) if status.success() => Ok(()),
        Ok(_) => Err("Failed to open material file".to_string()),
        Err(error) => Err(format!("Failed to open material file: {error}")),
    }
}

#[cfg(test)]
mod asset_tests {
    use super::*;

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
        let relative = relative_material_path(&project_path, &source.to_string_lossy()).unwrap().unwrap();
        assert!(!Path::new(&relative).is_absolute());
        assert_eq!(relative, "art/cover.png");
        assert_eq!(relative_material_path(&project_path, "Story_assets/cover.png").unwrap().as_deref(), Some("Story_assets/cover.png"));
        let assets_file = project_assets_dir(&project_path).unwrap().join("cover.png");
        let inside = relative_material_path(&project_path, &assets_file.to_string_lossy()).unwrap().unwrap();
        assert_eq!(inside, "Story_assets/cover.png");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn relative_material_path_reports_missing_source_instead_of_dropping_it() {
        let root = temp_dir("relative_missing");
        let project_path = root.join("project").join("Story.lorecraft");
        let missing = root.join("art").join("missing.png");
        let result = relative_material_path(&project_path, &missing.to_string_lossy());
        assert!(result.is_err());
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

    #[cfg(unix)]
    fn create_asset_symlink(original: &Path, link: &Path) -> std::io::Result<()> {
        std::os::unix::fs::symlink(original, link)
    }

    #[cfg(windows)]
    fn create_asset_symlink(original: &Path, link: &Path) -> std::io::Result<()> {
        std::os::windows::fs::symlink_file(original, link)
    }

    #[cfg(not(any(unix, windows)))]
    fn create_asset_symlink(_original: &Path, _link: &Path) -> std::io::Result<()> {
        Err(std::io::Error::new(std::io::ErrorKind::Unsupported, "symlinks unavailable"))
    }

    #[test]
    fn rejects_copying_material_to_valid_symlink_destination() {
        let root = temp_dir("asset_symlink_valid");
        let project_path = root.join("Story.lorecraft");
        let assets = project_assets_dir(&project_path).unwrap();
        fs::create_dir_all(&assets).unwrap();
        let source = root.join("art").join("cover.png");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, b"new image").unwrap();
        let target = root.join("outside.png");
        fs::write(&target, b"outside").unwrap();
        let destination = assets.join("cover.png");
        if create_asset_symlink(&target, &destination).is_err() {
            fs::remove_dir_all(root).unwrap();
            return;
        }
        let error = copy_material_into_project(&project_path, &source).expect_err("symlink destination was accepted");
        assert!(error.contains("symlink"), "unexpected error: {error}");
        assert_eq!(fs::read(&target).unwrap(), b"outside");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn rejects_copying_material_to_dangling_symlink_destination() {
        let root = temp_dir("asset_symlink_dangling");
        let project_path = root.join("Story.lorecraft");
        let assets = project_assets_dir(&project_path).unwrap();
        fs::create_dir_all(&assets).unwrap();
        let source = root.join("art").join("cover.png");
        fs::create_dir_all(source.parent().unwrap()).unwrap();
        fs::write(&source, b"new image").unwrap();
        let target = root.join("missing.png");
        let destination = assets.join("cover.png");
        if create_asset_symlink(&target, &destination).is_err() {
            fs::remove_dir_all(root).unwrap();
            return;
        }
        let error = copy_material_into_project(&project_path, &source).expect_err("dangling symlink destination was accepted");
        assert!(error.contains("symlink"), "unexpected error: {error}");
        assert!(!target.exists());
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

    #[test]
    fn autosave_names_are_deterministic_per_project_path() {
        let root = temp_dir("autosave_names");
        let first = root.join("one").join("story.lorecraft");
        let second = root.join("two").join("story.lorecraft");
        let first_name = autosave_slot_name(Some(&first));
        let second_name = autosave_slot_name(Some(&second));
        assert_eq!(first_name, autosave_slot_name(Some(&first)));
        assert_ne!(first_name, second_name);
        assert_eq!(autosave_slot_name(None), "autosave-unsaved.lorecraft");
        assert_ne!(autosave_slot_name(None), first_name);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn test_sanitize_filename() {
        assert_eq!(sanitize_filename("Inky & Lora: Across the Drafts"), "Inky & Lora-Across the Drafts");
        assert_eq!(sanitize_filename("   *?:|<>foo/bar...   "), "foo-bar");
        assert_eq!(sanitize_filename(""), "untitled");
        assert_eq!(sanitize_filename(":::"), "untitled");
        assert_eq!(sanitize_filename("   "), "untitled");
    }

    #[test]
    fn autosave_dir_uses_platform_user_data_and_temp_fallback() {
        let local = OsStr::new("C:\\Users\\tester\\AppData\\Local");
        let xdg = OsStr::new("/tmp/xdg-data");
        let home = OsStr::new("/home/tester");
        let temp = std::env::temp_dir();
        let resolved = resolve_app_data_dir(Some(local), Some(xdg), Some(home), &temp).join("autosave");
        #[cfg(target_os = "windows")]
        assert_eq!(resolved, PathBuf::from(local).join("LoreCraft").join("autosave"));
        #[cfg(target_os = "macos")]
        assert_eq!(resolved, PathBuf::from(home).join("Library").join("Application Support").join("LoreCraft").join("autosave"));
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        assert_eq!(resolved, PathBuf::from(xdg).join("lorecraft").join("autosave"));
        let fallback = resolve_app_data_dir(None, None, None, &temp).join("autosave");
        assert_eq!(fallback, temp.join("lorecraft").join("autosave"));
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        {
            let home_resolved = resolve_app_data_dir(None, None, Some(home), &temp).join("autosave");
            assert_eq!(home_resolved, PathBuf::from(home).join(".local").join("share").join("lorecraft").join("autosave"));
        }
    }

    #[test]
    fn autosave_writes_atomically_replaces_and_cleans_up() {
        let root = temp_dir("autosave_atomic");
        let directory = root.join("autosave");
        let source = root.join("project.lorecraft");
        let mut project = LoreCraftProject::new_empty("Draft");
        write_autosave_in(&directory, &project, Some(&source)).unwrap();
        let slot = directory.join(autosave_slot_name(Some(&source)));
        assert!(slot.is_file());
        assert_eq!(load_autosave_in(&directory).unwrap().project_name, "Draft");
        assert_eq!(load_autosave_source_path_in(&directory), Some(source.clone()));
        assert!(autosave_exists_in(&directory));
        assert!(!fs::read_dir(&directory).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().contains(".tmp-")));

        project.project_name = "Updated".into();
        write_autosave_in(&directory, &project, Some(&source)).unwrap();
        assert_eq!(load_autosave_in(&directory).unwrap().project_name, "Updated");
        assert!(!fs::read_dir(&directory).unwrap().flatten().any(|entry| entry.file_name().to_string_lossy().ends_with(".bak")));

        remove_autosave_in(&directory, Some(&source));
        assert!(!autosave_exists_in(&directory));
        assert!(load_autosave_in(&directory).is_err());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removing_one_autosave_slot_leaves_other_drafts_intact() {
        let root = temp_dir("autosave_scoped_remove");
        let directory = root.join("autosave");
        let source_a = root.join("a.lorecraft");
        let source_b = root.join("b.lorecraft");
        let mut project_a = LoreCraftProject::new_empty("Draft A");
        let mut project_b = LoreCraftProject::new_empty("Draft B");
        let mut unsaved = LoreCraftProject::new_empty("Unsaved");
        write_autosave_in(&directory, &project_a, Some(&source_a)).unwrap();
        write_autosave_in(&directory, &project_b, Some(&source_b)).unwrap();
        write_autosave_in(&directory, &unsaved, None).unwrap();
        project_a.project_name = "Draft A updated".into();
        project_b.project_name = "Draft B updated".into();
        unsaved.project_name = "Unsaved updated".into();
        write_autosave_in(&directory, &project_a, Some(&source_a)).unwrap();
        write_autosave_in(&directory, &project_b, Some(&source_b)).unwrap();
        write_autosave_in(&directory, &unsaved, None).unwrap();

        let slot_a = directory.join(autosave_slot_name(Some(&source_a)));
        let sidecar_a = autosave_sidecar_path(&slot_a);
        let slot_b = directory.join(autosave_slot_name(Some(&source_b)));
        let sidecar_b = autosave_sidecar_path(&slot_b);
        let unsaved_slot = directory.join(autosave_slot_name(None));
        assert!(slot_a.is_file() && sidecar_a.is_file());
        assert!(slot_b.is_file() && sidecar_b.is_file());
        assert!(unsaved_slot.is_file());

        remove_autosave_in(&directory, Some(&source_a));

        assert!(!slot_a.exists() && !sidecar_a.exists());
        assert!(slot_b.is_file() && sidecar_b.is_file());
        assert!(unsaved_slot.is_file());
        assert!(fs::read_to_string(sidecar_b).unwrap().contains("b.lorecraft"));
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn open_path_externally_rejects_dangerous_or_disallowed_extensions() {
        let disallowed = [
            Path::new("file.exe"),
            Path::new("script.bat"),
            Path::new("cmd.cmd"),
            Path::new("script.ps1"),
            Path::new("run.sh"),
            Path::new("malicious.msi"),
            Path::new("code.js"),
            Path::new("no_extension"),
        ];
        for path in disallowed {
            let res = open_path_externally(path);
            assert!(res.is_err(), "expected error for disallowed path: {path:?}");
            let err = res.unwrap_err();
            assert!(err.contains("disallowed extension"), "unexpected error: {err}");
        }
    }

    #[test]
    fn open_path_externally_allows_safe_extensions() {
        let allowed = [
            Path::new("art&photo|test;quote's.png"),
            Path::new("song&loop.mp3"),
            Path::new("voice.ogg"),
            Path::new("master.flac"),
            Path::new("loop.gif"),
            Path::new("sprite.bmp"),
            Path::new("anim.webp"),
            Path::new("IMAGE.JPG"),
        ];
        for path in allowed {
            assert!(is_safe_external_extension(path), "expected safe extension for: {path:?}");
        }
    }

    #[test]
    fn user_config_migrates_legacy_cwd_file_once() {
        let root = temp_dir("user_config_migration");
        let target_dir = root.join("appdata");
        let legacy_dir = root.join("cwd");
        fs::create_dir_all(&legacy_dir).unwrap();
        let target = target_dir.join("lorecraft_prefs.json");
        let legacy = legacy_dir.join("lorecraft_prefs.json");
        fs::write(&legacy, r#"{"lang":"Ru"}"#).unwrap();
        let loaded = read_with_legacy_migration(&target, &legacy).unwrap();
        assert_eq!(loaded, r#"{"lang":"Ru"}"#);
        assert_eq!(fs::read_to_string(&target).unwrap(), r#"{"lang":"Ru"}"#);
        assert!(!legacy.exists(), "legacy cwd file should be removed after migration");
        fs::write(&target, r#"{"lang":"Es"}"#).unwrap();
        fs::write(&legacy, r#"{"lang":"En"}"#).unwrap();
        assert_eq!(read_with_legacy_migration(&target, &legacy).unwrap(), r#"{"lang":"Es"}"#);
        assert!(legacy.exists(), "legacy file must not be touched when target already exists");
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn app_data_dir_contains_user_config_files() {
        let local = OsStr::new("C:\\Users\\tester\\AppData\\Local");
        let xdg = OsStr::new("/tmp/xdg-data");
        let home = OsStr::new("/home/tester");
        let temp = std::env::temp_dir();
        let resolved = resolve_app_data_dir(Some(local), Some(xdg), Some(home), &temp);
        #[cfg(target_os = "windows")]
        assert_eq!(resolved, PathBuf::from(local).join("LoreCraft"));
        #[cfg(target_os = "macos")]
        assert_eq!(resolved, PathBuf::from(home).join("Library").join("Application Support").join("LoreCraft"));
        #[cfg(not(any(target_os = "windows", target_os = "macos")))]
        assert_eq!(resolved, PathBuf::from(xdg).join("lorecraft"));
        assert_eq!(resolve_app_data_dir(Some(local), Some(xdg), Some(home), &temp), resolved);
    }

    #[test]
    fn open_command_never_uses_shell_for_metacharacter_filenames() {
        let names = ["art&photo.png", "a|b.mp3", "a;b.png", "quote\"file'.png"];
        for name in names {
            let path = Path::new("assets").join(name);
            let command = external_open_command(&path);
            let program = command.get_program().to_string_lossy().to_ascii_lowercase();
            assert!(
                !matches!(program.as_str(), "cmd" | "cmd.exe" | "sh" | "bash" | "powershell" | "powershell.exe" | "pwsh"),
                "unexpected shell program: {program}"
            );
            let args = command.get_args().collect::<Vec<_>>();
            assert_eq!(args, vec![path.as_os_str()]);
        }
    }
}
