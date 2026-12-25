use crate::app::{LoreCraftApp, Screen};
use crate::canvas::CanvasState;
use crate::graph::{NodeKind, WorkspaceProfile};
use crate::storage;
use std::path::PathBuf;

/// Returns whether `kind` can be created from `source_kind` in the active workspace profile.
pub fn creation_kind_allowed(profile: WorkspaceProfile, source_kind: Option<NodeKind>, kind: NodeKind) -> bool {
    if source_kind == Some(NodeKind::TitlePage)
        && !matches!(kind, NodeKind::Scene | NodeKind::Chapter | NodeKind::Comment | NodeKind::Material | NodeKind::Drawing)
    {
        return false;
    }
    let linear_profile = matches!(profile, WorkspaceProfile::Screenplay | WorkspaceProfile::Novel);
    if linear_profile && matches!(kind, NodeKind::Choice | NodeKind::Option | NodeKind::Quest) {
        return false;
    }
    if linear_profile && source_kind == Some(NodeKind::TitlePage) && kind == NodeKind::Chapter {
        return false;
    }
    true
}

impl LoreCraftApp {
    pub fn add_branch(&mut self, src: u64, kind: NodeKind) -> Option<u64> {
        let source_kind = self.project.node(src).map(|node| node.kind);
        if !creation_kind_allowed(self.project.profile, source_kind, kind) {
            return None;
        }
        let below = self.canvas.node_rects.get(&src).map(|rect| rect.height() / self.project.zoom.max(0.01) + 50.0).unwrap_or(300.0);
        let branch = crate::i18n::t(self.lang, "node.branch");
        let title = crate::i18n::node_label(kind, self.lang);
        let spine_child = self.project.node(src).and_then(|node| {
            node.outputs
                .iter()
                .filter_map(|port| port.target)
                .filter_map(|id| self.project.node(id))
                .find(|child| child.kind.is_spine())
                .map(|child| (child.id, child.kind))
        });
        let title_chapter = kind == NodeKind::Chapter && self.project.node(src).is_some_and(|node| node.kind == NodeKind::TitlePage);
        let created = if kind == NodeKind::Option {
            self.project.add_option_to_choice(src, below, branch, title)
        } else if kind.is_spine() && kind != NodeKind::End && !title_chapter && spine_child.is_some() {
            if let Some((next_id, _)) = spine_child {
                self.project.insert_node_between(src, next_id, kind, below, branch, title)
            } else {
                None
            }
        } else {
            let plot_child = self.project.node(src).is_some_and(|node| {
                node.outputs.iter().filter_map(|port| port.target).filter_map(|id| self.project.node(id)).any(|child| child.kind.is_spine())
            });
            if kind != NodeKind::Scene || !plot_child {
                let option_title = crate::i18n::node_label(NodeKind::Option, self.lang);
                self.project.add_typed_branch_with_option_title(src, kind, below, branch, title, option_title)
            } else {
                None
            }
        };
        if let Some(id) = created {
            if kind == NodeKind::Comment {
                if let Some(comment) = self.project.node_mut(id) {
                    comment.comment_created_at = Some(current_date_iso());
                }
            }
            self.canvas.invalidate_layout();
            let heights = self.canvas.layout_heights(&self.project, self.reading_mode);
            crate::layout::auto_layout_with_heights(&mut self.project, &heights, self.reading_mode, crate::node_ui::layout_metrics());
            self.canvas.pending_center_id = None;
            self.canvas.pending_center_top_id = Some(id);
        }
        created
    }

    pub fn open_project_dialog(&mut self) {
        if let Some(path) = storage::pick_open_project_path() {
            self.open_project_from_path(path);
        }
    }

    pub fn open_project_from_path(&mut self, path: PathBuf) {
        let mut asset_warnings = Vec::new();
        let mut project = match storage::load_project(&path) {
            Ok(project) => project,
            Err(err) => {
                self.status_msg = err;
                return;
            }
        };
        if let Some(assets_dir) = storage::project_assets_dir(&path) {
            match storage::extract_zip_bundle_assets(&path, &assets_dir) {
                Ok((_, warnings)) => asset_warnings.extend(warnings),
                Err(err) => {
                    self.status_msg = err;
                    return;
                }
            }
            // N3: When the bundle stem changed (e.g., story.lorecraft -> renamed.lorecraft),
            // rewrite material_path references from old_stem_assets/<file> to new_stem_assets/<file>
            // when <file> was extracted into the new stem's assets directory.
            let new_stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("");
            if !new_stem.is_empty() {
                let new_prefix = format!("{new_stem}_assets/");
                for node in &mut project.nodes {
                    let Some(stored) = node.material_path.as_deref() else { continue };
                    let normalized = stored.trim().replace('\\', "/");
                    if normalized.is_empty() || normalized.starts_with(&new_prefix) {
                        continue;
                    }
                    let Some(index) = normalized.find("_assets/") else { continue };
                    let rest = &normalized[index + "_assets/".len()..];
                    if rest.is_empty() || !assets_dir.join(rest).is_file() {
                        continue;
                    }
                    node.material_path = Some(format!("{new_prefix}{rest}"));
                }
            }
        }
        self.audio.stop();
        storage::add_recent(&path);
        self.recent_files = storage::load_recent();
        self.project = project;
        crate::layout::auto_layout(&mut self.project, self.reading_mode, crate::node_ui::layout_metrics());
        self.project_path = Some(path.clone());
        self.file_stamp = storage::file_stamp(&path).ok();
        self.last_file_check = std::time::Instant::now();
        self.external_change_pending = false;
        self.suppress_external_prompt = false;
        self.canvas = CanvasState::default();
        self.canvas.prime_story_content(&self.project);
        self.activate_first_node();
        self.screen = Screen::Editor;
        self.status_msg = crate::i18n::t(self.lang, "status.opened").to_string();
        if !asset_warnings.is_empty() {
            self.status_msg = format!("{} ({})", self.status_msg, asset_warnings.join("; "));
        }
        self.mark_saved_snapshot();
        self.reset_history();
        self.last_autosave = std::time::Instant::now();
        if !self.show_recovery_prompt {
            storage::remove_autosave(Some(&path));
        }
        self.has_open_project = true;
        self.focus_mode = false;
        self.editing_drawing_id = None;
        self.playtest.open = false;
    }

    pub fn save_project_as(&mut self) -> bool {
        let (path, is_new) = match storage::pick_new_project_path(
            self.project
                .nodes
                .iter()
                .find(|node| node.kind == NodeKind::TitlePage)
                .and_then(|node| node.title_page.as_ref())
                .map(|meta| meta.title.trim())
                .filter(|title| !title.is_empty())
                .unwrap_or(&self.project.project_name),
        ) {
            Some(p) => (p, true),
            None => return false,
        };
        let conflict = self.external_change_pending
            || match self.file_stamp.as_ref() {
                Some(stamp) => storage::file_stamp(&path).map(|current| current != *stamp).unwrap_or(true),
                None => path.exists(),
            };
        if !is_new && conflict {
            self.external_change_pending = true;
            self.status_msg = crate::i18n::t(self.lang, "external_change.status").to_string();
            return false;
        }
        self.write_project_to_path(path, is_new, self.file_stamp.clone())
    }

    pub fn save_current_project(&mut self) -> bool {
        let (path, is_new) = match &self.project_path {
            Some(p) => (p.clone(), false),
            None => match storage::pick_new_project_path(
                self.project
                    .nodes
                    .iter()
                    .find(|node| node.kind == NodeKind::TitlePage)
                    .and_then(|node| node.title_page.as_ref())
                    .map(|meta| meta.title.trim())
                    .filter(|title| !title.is_empty())
                    .unwrap_or(&self.project.project_name),
            ) {
                Some(p) => (p, true),
                None => return false,
            },
        };
        let conflict = self.external_change_pending
            || match self.file_stamp.as_ref() {
                Some(stamp) => storage::file_stamp(&path).map(|current| current != *stamp).unwrap_or(true),
                None => path.exists(),
            };
        if !is_new && conflict {
            self.external_change_pending = true;
            self.status_msg = crate::i18n::t(self.lang, "external_change.status").to_string();
            return false;
        }
        self.write_project_to_path(path, is_new, self.file_stamp.clone())
    }

    fn write_project_to_path(&mut self, path: std::path::PathBuf, is_new: bool, expected_stamp: Option<storage::FileStamp>) -> bool {
        if is_new {
            self.project.project_name =
                path.file_stem().and_then(|s| s.to_str()).unwrap_or_else(|| crate::i18n::t(self.lang, "tab.untitled")).to_string();
        }
        let old_path = self.project_path.clone();
        let old_assets_dir = old_path.as_deref().and_then(storage::project_assets_dir);
        let new_assets_dir = storage::project_assets_dir(&path);
        let remap_assets = old_assets_dir.is_some() && new_assets_dir.is_some() && old_assets_dir != new_assets_dir;
        let old_assets_name = old_assets_dir.as_ref().and_then(|dir| dir.file_name()).and_then(|name| name.to_str()).map(str::to_string);
        let new_assets_name = new_assets_dir.as_ref().and_then(|dir| dir.file_name()).and_then(|name| name.to_str()).map(str::to_string);
        let original_material_paths: Vec<Option<String>> = self.project.nodes.iter().map(|node| node.material_path.clone()).collect();
        let mut material_warnings: Vec<String> = Vec::new();
        for node in &mut self.project.nodes {
            let Some(stored) = node.material_path.as_deref().map(str::trim).filter(|value| !value.is_empty()).map(str::to_string) else {
                node.material_path = None;
                continue;
            };
            if remap_assets {
                if let (Some(old_path), Some(old_dir), Some(new_dir), Some(old_name), Some(new_name)) =
                    (old_path.as_deref(), old_assets_dir.as_ref(), new_assets_dir.as_ref(), old_assets_name.as_deref(), new_assets_name.as_deref())
                {
                    let normalized = stored.replace('\\', "/");
                    let old_reference = if let Some(rest) = normalized.strip_prefix(&format!("{old_name}/")) {
                        Some(rest.to_string())
                    } else if std::path::Path::new(&stored).is_absolute() {
                        storage::resolve_material_asset_path(old_path, &stored).ok().and_then(|resolved| {
                            let canonical_old = old_dir.canonicalize().ok()?;
                            let canonical_resolved = resolved.canonicalize().ok()?;
                            canonical_resolved.strip_prefix(&canonical_old).ok().and_then(|rest| rest.to_str()).map(|rest| rest.replace('\\', "/"))
                        })
                    } else {
                        None
                    };
                    if let Some(rest) = old_reference.filter(|rest| !rest.is_empty()) {
                        match storage::resolve_material_asset_path(old_path, &stored) {
                            Ok(source) => match copy_asset_into_dir(&source, new_dir, &rest) {
                                Ok(()) => {
                                    node.material_path = Some(format!("{new_name}/{rest}"));
                                    continue;
                                }
                                Err(error) => {
                                    material_warnings.push(format!("{stored}: {error}"));
                                    continue;
                                }
                            },
                            Err(error) => {
                                material_warnings.push(error);
                                continue;
                            }
                        }
                    }
                }
            }
            match storage::relative_material_path(&path, &stored) {
                Ok(Some(relative)) => match storage::resolve_material_asset_path(&path, &relative) {
                    Ok(resolved) => match std::fs::read(&resolved) {
                        Ok(_) => node.material_path = Some(relative),
                        Err(error) => material_warnings.push(format!("{relative}: {error}")),
                    },
                    Err(error) => material_warnings.push(error),
                },
                Ok(None) => {}
                Err(error) => material_warnings.push(error),
            }
        }
        let save_result = match expected_stamp.as_ref() {
            Some(stamp) => storage::save_project_if_unchanged(&path, &self.project, stamp),
            None => storage::save_project(&path, &self.project),
        };
        match save_result {
            Ok(()) => {
                if is_new {
                    storage::add_recent(&path);
                    self.recent_files = storage::load_recent();
                    self.project_path = Some(path.clone());
                }
                self.file_stamp = storage::file_stamp(&path).ok();
                self.last_file_check = std::time::Instant::now();
                self.external_change_pending = false;
                self.suppress_external_prompt = false;
                let name = path.file_name().map(|s| s.to_string_lossy()).unwrap_or_else(|| path.to_string_lossy());
                self.status_msg = format!("{}: {}", crate::i18n::t(self.lang, "status.saved"), name);
                if !material_warnings.is_empty() {
                    let warning = crate::i18n::t(self.lang, "material.copy_warning").replace("{error}", &material_warnings.join("; "));
                    self.status_msg = format!("{} {}", self.status_msg, warning);
                }
                self.mark_saved_snapshot();
                if !self.show_recovery_prompt {
                    storage::remove_autosave(Some(&path));
                }
                true
            }
            Err(err) => {
                for (node, original) in self.project.nodes.iter_mut().zip(original_material_paths) {
                    node.material_path = original;
                }
                self.status_msg = err;
                false
            }
        }
    }

    pub fn poll_external_file_change(&mut self) -> bool {
        if !self.has_open_project || self.external_change_pending || self.suppress_external_prompt {
            return self.external_change_pending;
        }
        let Some(path) = self.project_path.as_ref() else {
            return false;
        };
        let Some(stamp) = self.file_stamp.as_ref() else {
            return false;
        };
        if self.last_file_check.elapsed() < std::time::Duration::from_millis(1500) {
            return false;
        }
        self.last_file_check = std::time::Instant::now();
        if storage::file_stamp(path).map(|current| &current != stamp).unwrap_or(true) {
            self.external_change_pending = true;
            self.status_msg = crate::i18n::t(self.lang, "external_change.status").to_string();
            return true;
        }
        false
    }

    pub fn reload_external_change(&mut self) {
        let Some(path) = self.project_path.clone() else {
            self.external_change_pending = false;
            return;
        };
        self.open_project_from_path(path);
    }

    pub fn overwrite_external_change(&mut self) {
        let Some(path) = self.project_path.clone() else {
            self.external_change_pending = false;
            return;
        };
        self.write_project_to_path(path, false, None);
    }

    pub fn mark_saved_snapshot(&mut self) {
        self.saved_project = Some(self.project.clone());
    }

    pub fn is_dirty(&self) -> bool {
        self.has_open_project && !self.saved_project.as_ref().is_some_and(|saved| self.project.same_content(saved))
    }
}

/// Copies an asset into `assets_dir` at `relative` while rejecting symlinks and conflicting files.
fn copy_asset_into_dir(source: &std::path::Path, assets_dir: &std::path::Path, relative: &str) -> Result<(), String> {
    let relative_path = std::path::Path::new(relative);
    for component in relative_path.components() {
        if !matches!(component, std::path::Component::Normal(_)) {
            return Err(format!("Invalid asset path '{relative}'"));
        }
    }
    let data = std::fs::read(source).map_err(|error| format!("Failed to read asset: {error}"))?;
    match std::fs::symlink_metadata(assets_dir) {
        Ok(metadata) if metadata.file_type().is_symlink() => {
            return Err(format!("Refusing to copy asset through symlink: {}", assets_dir.display()));
        }
        Ok(metadata) if !metadata.is_dir() => {
            return Err(format!("Assets destination is not a directory: {}", assets_dir.display()));
        }
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::create_dir_all(assets_dir).map_err(|error| format!("Failed to create assets directory: {error}"))?;
        }
        Err(error) => return Err(format!("Failed to inspect assets directory: {error}")),
    }
    let mut current = assets_dir.to_path_buf();
    let mut components = relative_path.components().peekable();
    while let Some(component) = components.next() {
        current.push(component);
        let is_destination = components.peek().is_none();
        match std::fs::symlink_metadata(&current) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err(format!("Refusing to copy asset through symlink: {}", current.display()));
            }
            Ok(metadata) if is_destination && metadata.is_dir() => {
                return Err(format!("Asset destination is a directory: {}", current.display()));
            }
            Ok(metadata) if !is_destination && !metadata.is_dir() => {
                return Err(format!("Asset destination parent is not a directory: {}", current.display()));
            }
            Ok(_) if is_destination => {
                let existing = std::fs::read(&current).map_err(|error| format!("Failed to read existing asset: {error}"))?;
                if existing != data {
                    return Err(format!("Refusing to overwrite existing asset with different contents: {}", current.display()));
                }
                return Ok(());
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if is_destination {
                    std::fs::write(&current, &data).map_err(|error| format!("Failed to copy asset: {error}"))?;
                } else {
                    std::fs::create_dir(&current).map_err(|error| format!("Failed to create assets directory: {error}"))?;
                }
            }
            Err(error) => return Err(format!("Failed to inspect asset destination: {error}")),
        }
    }
    Ok(())
}

/// Current UTC date formatted as `YYYY-MM-DD`.
pub fn current_date_iso() -> String {
    let days = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|duration| (duration.as_secs() / 86_400) as i64).unwrap_or(0);
    format_date_from_days(days)
}

fn format_date_from_days(days: i64) -> String {
    let z = days + 719_468;
    let era = (if z >= 0 { z } else { z - 146_096 }) / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod dirty_tests {
    use super::*;
    use crate::characters::{Character, StateChange, StateOp};
    use crate::graph::{LoreCraftProject, OptionMode};
    #[test]
    fn reopened_freshly_saved_project_is_not_dirty() {
        use crate::graph::{DrawingStroke, MaterialKind};
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("lorecraft_reopen_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("story.lorecraft");

        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let choice = project.add_typed_branch(scene, NodeKind::Choice, 300.0, "Branch", "Choice").unwrap();
        let option = project.node(choice).unwrap().outputs[0].target.unwrap();
        project.node_mut(choice).unwrap().primary_option_id = Some(option);
        let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();
        project.node_mut(material).unwrap().material_path = Some("test_assets/cover.png".into());
        project.node_mut(material).unwrap().material_kind = Some(MaterialKind::Image);
        let drawing = project.add_typed_branch(scene, NodeKind::Drawing, 300.0, "Branch", "Drawing").unwrap();
        project.node_mut(drawing).unwrap().drawing_strokes.push(DrawingStroke {
            color: [30, 32, 36, 255],
            width: 4.0,
            points: vec![[0.0, 0.0], [40.0, 60.0]],
        });

        let mut app = LoreCraftApp { project, project_path: Some(path.clone()), has_open_project: true, ..Default::default() };
        assert!(app.save_current_project());
        assert!(!app.is_dirty());

        app.project.nodes[0].title = "Unsaved edit".into();
        assert!(app.is_dirty());

        app.open_project_from_path(path.clone());
        assert!(!app.is_dirty());
        assert_eq!(app.project.node(choice).unwrap().primary_option_id, Some(option));
        assert_eq!(app.project.node(material).unwrap().material_kind, Some(MaterialKind::Image));
        assert_eq!(app.project.node(drawing).unwrap().drawing_strokes.len(), 1);

        app.project.nodes[0].title = "User edit after open".into();
        assert!(app.is_dirty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn first_frame_after_open_does_not_mark_project_dirty() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("lorecraft_frame_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("story.lorecraft");

        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        project.node_mut(scene).unwrap().content = "A saved scene with enough words to trigger auto branch creation.".into();
        let mut app =
            LoreCraftApp { project, project_path: Some(path.clone()), has_open_project: true, screen: Screen::Editor, ..Default::default() };
        assert!(app.save_current_project());
        app.open_project_from_path(path.clone());
        assert!(!app.is_dirty());

        let ctx = eframe::egui::Context::default();
        let input = eframe::egui::RawInput {
            screen_rect: Some(eframe::egui::Rect::from_min_size(eframe::egui::pos2(0.0, 0.0), eframe::egui::vec2(1280.0, 720.0))),
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| crate::ui::render(&mut app, ctx));
        assert!(!app.is_dirty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn camera_changes_do_not_make_project_dirty() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("test"), has_open_project: true, ..Default::default() };
        app.mark_saved_snapshot();
        app.project.zoom = 0.63;
        app.project.pan = [12.0, -34.0];
        assert!(!app.is_dirty());
    }

    #[test]
    fn position_change_does_not_make_project_dirty() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("test"), has_open_project: true, ..Default::default() };
        app.mark_saved_snapshot();
        app.project.nodes[0].pos = [42.0, 84.0];
        assert!(!app.is_dirty());
    }

    #[test]
    fn all_project_edits_are_dirty() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("test"), has_open_project: true, ..Default::default() };
        app.project.characters.push(Character {
            id: 42,
            name: "Ada".into(),
            role: "Guide".into(),
            age: "30".into(),
            color: [1, 2, 3],
            vars: Vec::new(),
            icon: None,
            icon_hidden: false,
        });
        app.mark_saved_snapshot();
        let original = app.project.clone();
        let edits: &[fn(&mut LoreCraftProject)] = &[
            |p| {
                if let Some(meta) = p.nodes[0].title_page.as_mut() {
                    meta.author = "Author".into();
                    meta.draft_date = "Date".into();
                    meta.contact = "Contact".into();
                    meta.logline = "Logline".into();
                }
            },
            |p| p.nodes[0].location = "Harbor".into(),
            |p| p.nodes[0].state_changes.push(StateChange { character_id: 42, key: "mood".into(), op: StateOp::Set, value: "calm".into() }),
            |p| p.nodes[0].option_mode = OptionMode::Branch,
            |p| p.nodes[0].redirect_target = Some(2),
            |p| p.nodes[0].comment_note = Some("Review note".into()),
            |p| p.nodes[0].comment_hidden = true,
            |p| p.project_name = "Renamed".into(),
            |p| p.characters[0].name = "Bea".into(),
            |p| p.characters[0].age = "31".into(),
            |p| p.characters[0].icon = Some(vec![123]),
        ];
        for edit in edits {
            app.project = original.clone();
            edit(&mut app.project);
            assert!(app.is_dirty());
        }
    }

    #[test]
    fn external_change_blocks_save_and_clears_after_overwrite_and_reload() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("lorecraft_external_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("story.lorecraft");
        let mut app = LoreCraftApp {
            project: LoreCraftProject::new_empty("test"),
            project_path: Some(path.clone()),
            has_open_project: true,
            ..Default::default()
        };
        assert!(app.save_current_project());
        let mut external = app.project.clone();
        external.project_name = "External writer".into();
        storage::save_project(&path, &external).unwrap();
        let external_bytes = std::fs::read(&path).unwrap();
        app.project.project_name = "Local edit".into();
        assert!(!app.save_current_project());
        assert!(app.external_change_pending);
        assert_eq!(std::fs::read(&path).unwrap(), external_bytes);
        app.overwrite_external_change();
        assert!(!app.external_change_pending);
        assert_eq!(app.file_stamp, storage::file_stamp(&path).ok());
        let mut external_two = app.project.clone();
        external_two.project_name = "Second external writer".into();
        storage::save_project(&path, &external_two).unwrap();
        app.reload_external_change();
        assert!(!app.external_change_pending);
        assert_eq!(app.project.project_name, "Second external writer");
        assert_eq!(app.file_stamp, storage::file_stamp(&path).ok());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn failed_material_copy_preserves_original_path_and_warns() {
        crate::i18n::_init_maps();
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("lorecraft_material_warning_{}_{}", std::process::id(), stamp));
        let project_dir = dir.join("project");
        std::fs::create_dir_all(&project_dir).unwrap();
        let path = project_dir.join("story.lorecraft");
        let missing = dir.join("art").join("missing.png");
        let missing_text = missing.to_string_lossy().into_owned();

        let mut project = LoreCraftProject::new_empty("test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();
        project.node_mut(material).unwrap().material_path = Some(missing_text.clone());

        let mut app =
            LoreCraftApp { project, project_path: Some(path.clone()), has_open_project: true, lang: crate::i18n::Lang::En, ..Default::default() };
        assert!(app.save_current_project());
        assert_eq!(app.project.node(material).unwrap().material_path.as_deref(), Some(missing_text.as_str()));
        assert!(app.status_msg.contains("original path"), "status: {}", app.status_msg);
        let saved = storage::load_project(&path).unwrap();
        assert_eq!(saved.node(material).unwrap().material_path.as_deref(), Some(missing_text.as_str()));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn comment_creation_populates_current_date() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("test"), has_open_project: true, ..Default::default() };
        let scene = app.project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let comment = app.add_branch(scene, NodeKind::Comment).unwrap();
        let created_at = app.project.node(comment).unwrap().comment_created_at.clone().unwrap();
        let parts: Vec<_> = created_at.split('-').collect();
        assert_eq!(parts.len(), 3);
        assert_eq!(parts[0].len(), 4);
        assert_eq!(parts[1].len(), 2);
        assert_eq!(parts[2].len(), 2);
    }

    #[test]
    fn formats_unix_epoch_days_as_iso_dates() {
        assert_eq!(format_date_from_days(0), "1970-01-01");
        assert_eq!(format_date_from_days(10_957), "2000-01-01");
        assert_eq!(format_date_from_days(19_782), "2024-02-29");
    }

    #[test]
    fn linear_profiles_hide_branching_and_parallel_act_creation() {
        for profile in [WorkspaceProfile::Screenplay, WorkspaceProfile::Novel] {
            assert!(!creation_kind_allowed(profile, Some(NodeKind::Scene), NodeKind::Choice));
            assert!(!creation_kind_allowed(profile, Some(NodeKind::Choice), NodeKind::Option));
            assert!(!creation_kind_allowed(profile, Some(NodeKind::Scene), NodeKind::Quest));
            assert!(!creation_kind_allowed(profile, Some(NodeKind::TitlePage), NodeKind::Chapter));
            assert!(creation_kind_allowed(profile, Some(NodeKind::TitlePage), NodeKind::Scene));
            assert!(creation_kind_allowed(profile, Some(NodeKind::Chapter), NodeKind::Scene));
        }
        assert!(creation_kind_allowed(WorkspaceProfile::Game, Some(NodeKind::Scene), NodeKind::Choice));
        assert!(creation_kind_allowed(WorkspaceProfile::Game, Some(NodeKind::Scene), NodeKind::Quest));
        assert!(creation_kind_allowed(WorkspaceProfile::Game, Some(NodeKind::TitlePage), NodeKind::Chapter));
    }

    #[test]
    fn add_branch_enforces_linear_profile_creation_guard() {
        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("Linear"), has_open_project: true, ..Default::default() };
        app.project.profile = WorkspaceProfile::Screenplay;
        let title = app.project.nodes.iter().find(|node| node.kind == NodeKind::TitlePage).unwrap().id;
        let scene = app.project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let before = app.project.nodes.len();
        assert!(app.add_branch(scene, NodeKind::Choice).is_none());
        assert!(app.add_branch(scene, NodeKind::Quest).is_none());
        assert!(app.add_branch(title, NodeKind::Chapter).is_none());
        assert_eq!(app.project.nodes.len(), before);
    }

    #[test]
    fn ui_save_plain_json_and_reload_zip_bundle_with_asset_roundtrip() {
        use crate::graph::MaterialKind;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("lorecraft_bundle_roundtrip_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("story.lorecraft");

        let mut project = LoreCraftProject::new_empty("Bundle Test");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();

        let assets_dir = dir.join("story_assets");
        std::fs::create_dir_all(&assets_dir).unwrap();
        let cover_source = assets_dir.join("cover.png");
        std::fs::write(&cover_source, b"fake-png-bytes").unwrap();
        project.node_mut(material).unwrap().material_path = Some("story_assets/cover.png".into());
        project.node_mut(material).unwrap().material_kind = Some(MaterialKind::Image);

        let mut app = LoreCraftApp { project, project_path: Some(path.clone()), has_open_project: true, ..Default::default() };

        assert!(app.save_current_project());
        assert!(!app.is_dirty());

        // Default save is readable plain JSON plus the sibling assets directory.
        let bytes = std::fs::read(&path).unwrap();
        assert!(!bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04]));
        let saved_text = String::from_utf8(bytes).unwrap();
        assert!(saved_text.contains("\"project_name\": \"Bundle Test\""));
        assert_eq!(std::fs::read(assets_dir.join("cover.png")).unwrap(), b"fake-png-bytes");

        // Reload app from path
        app.open_project_from_path(path.clone());
        assert!(!app.is_dirty());
        assert_eq!(app.project.project_name, "Bundle Test");
        let loaded_mat = app.project.node(material).unwrap();
        assert!(loaded_mat.material_path.is_some());

        let resolved_asset = storage::resolve_material_asset_path(&path, loaded_mat.material_path.as_deref().unwrap()).unwrap();
        assert_eq!(std::fs::read(resolved_asset).unwrap(), b"fake-png-bytes");

        // Explicit ZIP bundles remain loadable.
        let bundle_path = dir.join("bundle.lorecraft");
        let mut bundle_project = app.project.clone();
        bundle_project.node_mut(material).unwrap().material_path = Some("bundle_assets/cover.png".into());
        storage::save_project_bundle(&bundle_path, &bundle_project, &[("assets/cover.png".into(), b"fake-png-bytes".to_vec())]).unwrap();
        let bundle_bytes = std::fs::read(&bundle_path).unwrap();
        assert!(bundle_bytes.starts_with(&[0x50, 0x4b, 0x03, 0x04]));
        assert!(bundle_bytes.windows(b"project.json".len()).any(|window| window == b"project.json"));
        assert!(bundle_bytes.windows(b"assets/cover.png".len()).any(|window| window == b"assets/cover.png"));
        app.open_project_from_path(bundle_path.clone());
        assert!(!app.is_dirty());
        let loaded_mat = app.project.node(material).unwrap();
        let resolved_asset = storage::resolve_material_asset_path(&bundle_path, loaded_mat.material_path.as_deref().unwrap()).unwrap();
        assert_eq!(std::fs::read(resolved_asset).unwrap(), b"fake-png-bytes");

        // Verify legacy plain JSON still loads cleanly
        let legacy_path = dir.join("legacy.lorecraft");
        let plain_json = serde_json::to_string_pretty(&app.project).unwrap();
        std::fs::write(&legacy_path, plain_json).unwrap();

        app.open_project_from_path(legacy_path);
        assert!(!app.is_dirty());
        assert_eq!(app.project.project_name, "Bundle Test");

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn opening_moved_zip_bundle_extracts_assets_into_stem_assets_dir() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let root = std::env::temp_dir().join(format!("lorecraft_moved_bundle_{}_{}", std::process::id(), stamp));
        let source_dir = root.join("source");
        let target_dir = root.join("target");
        std::fs::create_dir_all(&source_dir).unwrap();
        std::fs::create_dir_all(&target_dir).unwrap();
        let source_path = source_dir.join("story.lorecraft");
        let target_path = target_dir.join("story.lorecraft");

        let mut project = LoreCraftProject::new_empty("Moved Bundle");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();
        project.node_mut(material).unwrap().material_path = Some("story_assets/cover.png".into());
        storage::save_project_bundle(&source_path, &project, &[("assets/cover.png".into(), b"archived-png".to_vec())]).unwrap();
        std::fs::copy(&source_path, &target_path).unwrap();
        std::fs::remove_dir_all(&source_dir).unwrap();

        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("Empty"), ..Default::default() };
        app.open_project_from_path(target_path.clone());
        assert_eq!(app.project.project_name, "Moved Bundle");
        assert_eq!(app.project.node(material).unwrap().material_path.as_deref(), Some("story_assets/cover.png"));
        assert_eq!(std::fs::read(target_dir.join("story_assets").join("cover.png")).unwrap(), b"archived-png");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn opening_renamed_zip_bundle_rewrites_material_paths_to_new_stem() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let root = std::env::temp_dir().join(format!("lorecraft_renamed_bundle_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&root).unwrap();
        let source_path = root.join("story.lorecraft");
        let renamed_path = root.join("renamed.lorecraft");

        let mut project = LoreCraftProject::new_empty("Renamed Bundle");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();
        project.node_mut(material).unwrap().material_path = Some("story_assets/cover.png".into());
        storage::save_project_bundle(&source_path, &project, &[("assets/cover.png".into(), b"archived-png".to_vec())]).unwrap();
        std::fs::copy(&source_path, &renamed_path).unwrap();

        let mut app = LoreCraftApp { project: LoreCraftProject::new_empty("Empty"), ..Default::default() };
        app.open_project_from_path(renamed_path.clone());
        assert_eq!(app.project.project_name, "Renamed Bundle");
        assert_eq!(app.project.node(material).unwrap().material_path.as_deref(), Some("renamed_assets/cover.png"));
        assert_eq!(std::fs::read(root.join("renamed_assets").join("cover.png")).unwrap(), b"archived-png");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn save_as_to_new_stem_copies_referenced_assets() {
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|v| v.as_nanos()).unwrap_or(0);
        let dir = std::env::temp_dir().join(format!("lorecraft_save_as_assets_{}_{}", std::process::id(), stamp));
        std::fs::create_dir_all(&dir).unwrap();
        let old_path = dir.join("story.lorecraft");
        let new_path = dir.join("story2.lorecraft");
        let old_assets = dir.join("story_assets");
        std::fs::create_dir_all(&old_assets).unwrap();
        std::fs::write(old_assets.join("cover.png"), b"asset-bytes").unwrap();

        let mut project = LoreCraftProject::new_empty("Story");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        let material = project.add_typed_branch(scene, NodeKind::Material, 300.0, "Branch", "Material").unwrap();
        project.node_mut(material).unwrap().material_path = Some("story_assets/cover.png".into());

        let mut app = LoreCraftApp { project, project_path: Some(old_path.clone()), has_open_project: true, ..Default::default() };
        assert!(app.write_project_to_path(new_path.clone(), true, None));

        assert!(std::fs::read(&new_path).unwrap().starts_with(b"{"));
        assert_eq!(std::fs::read(dir.join("story2_assets").join("cover.png")).unwrap(), b"asset-bytes");
        let saved = storage::load_project(&new_path).unwrap();
        assert_eq!(saved.node(material).unwrap().material_path.as_deref(), Some("story2_assets/cover.png"));
        assert_eq!(app.project.node(material).unwrap().material_path.as_deref(), Some("story2_assets/cover.png"));
        assert_eq!(std::fs::read(old_assets.join("cover.png")).unwrap(), b"asset-bytes");
        let _ = std::fs::remove_dir_all(dir);
    }
}
