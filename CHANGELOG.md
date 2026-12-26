# Changelog

All notable changes to LoreCraft are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.3.2] - 2026-12-26

### Added
- **Godot 4 runner**: zero-dependency `docs/godot/LoreCraftRunner.gd` and `docs/godot/README.md` consuming `engine-json`.
- **Docs metadata**: `.gitattributes` marks `docs/**` as `linguist-documentation` to keep the GitHub language bar 100% Rust.

### Changed
- **Release CI gate**: `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` now run before release build/publish.
- **Unity runner**: revisit for iterative traversal, `Option.redirect_target` priority, and `variables` handling.

### Fixed
- **N1**: bundle asset references refresh on save.
- **N2**: asset conflicts warn instead of aborting a save.
- **N3**: renamed bundle asset paths are rewritten.
- **N4**: plain JSON output enforces the 50 MiB check.
- **U1/U2**: Unity runner supports revisit and `Option.redirect_target` matching Playtest.

## [0.3.1] - 2026-12-26

### Fixed
- Plain-JSON projects now save as plain JSON by default; opening a `.lorecraft` ZIP bundle extracts embedded assets.
- Save As copies referenced assets to the new project location.
- MCP preserves `.lorecraft` ZIP containers when writing.
- Enforced 50 MiB / 256-entry bundle save limits.
- Hardened autosave against symlinks and `next_id` collisions.
- Preferences/About modals close on Escape; removed duplicate Help menu entries.
- Suppressed external-change Cancel side effects.
- Eliminated phantom Script dirty state and undo entries.
- Scoped sprint key handling to sprint mode.
- Export writes atomically and matches the selected format.
- Dropped `.m4a` from audio classification.
- Fixed Escape layering.
- Shared `story_start` handling.
- Filtered `engine-json` editor links.
- Unity runner: iterative loop, `redirect_target` support, and `variables` handling.
- Zero-clone edit diff.
- O(N) reading BFS.
- O(1) canvas lookups.
- Content-hash `FileStamp`.

### CI/Release
- Read-only workflow permissions.

## [0.3.0] - 2026-12-25

### Added
- **Format**: Backwards-compatible ZIP-bundle `.lorecraft` support in `lorecraft-core` (`project.json` with Deflate + embedded `assets/` with Stored compression, magic-byte auto-detection for legacy plain JSON, zip-slip rejection, 50 MiB uncompressed cap, entry-count limit).
- **UI**: UI project saves now write portable `.lorecraft` ZIP bundles containing referenced material assets (preserving original `material_path` with a warning on unreadable assets; legacy JSON remains readable).
- **Core/UI**: `StoryVariable` / `VariableKind` (`Bool`, `Int`, `String`) model and `Variables` tab in Story Bible with full undo/redo and `en`/`ru`/`es` localization parity.
- **Docs**: Zero-dependency Unity C# `engine-json` runner example (`docs/unity/LoreCraftRunner.cs` and `docs/unity/README.md`).
- **CI/Release**: `macos-latest` (`macos-aarch64`) release build packaging in `.github/workflows/release.yml` (unsigned).

## [0.2.5] - 2026-12-25

### Fixed
- Scoped autosave removal so saving or opening one project never deletes other projects' drafts (with regression test).
- `lorecraft-cli export --output` now refuses to overwrite the input file or any existing `.lorecraft` file.
- Recovering an autosave draft now detects conflicts with a newer on-disk target file before the first save.
- Failed material asset copies now preserve the original `material_path` and show a localized warning instead of silently dropping it.
- MCP: added external-change conflict detection before writes; enforced shared graph rules (no child under `End`, no `Option` under `Scene`, full `redirect_target` support for `Jump`); rejected only newly introduced diagnostics instead of blocking edits on pre-existing ones; validated `primary_option_id` before `repair()`; rejected `update_node.body` on multi-line Dialogue nodes with guidance to use `dialogue_lines`.
- Storage/Audio: moved `lorecraft_prefs.json` and `lorecraft_recent.json` out of `cwd` into the OS user data directory with safe one-time migration; removed unsupported `m4a` from audio filters and allowlist.

### Security
- Windows: replaced `cmd /C start` in `open_path_externally` with direct `explorer` invocation (no shell, no `unsafe`) and enforced an image/audio extension allowlist.

### CI/Release
- Restricted `contents: write` strictly to the `release` job; added `--locked` to CI and release builds/tests; enabled `cargo test --workspace --locked` in `release.yml`; enforced `cargo clippy --workspace --all-targets -- -D warnings` in CI and cleared pre-existing warnings.

## [0.2.4] - 2026-12-25

### Added
- Final Draft-style `Script` mode in Focus (US Letter paper sheet, Dark Paper night toggle, visual page breaks every 55 lines, Fountain-compatible line classification including `.` scene headings and `#` headers, Enter/Tab/Backspace keyboard flow, clickable/auto-scrolling error highlight banner with focus-restoring dismiss, and safe `script_text` storage).
- `Export Options` modal (`File -> Export`) with format selector, optional Comment/TODO filters, chapter range (`All` / `From -> To`), and live node count summary.
- `Clear Recent` button on the welcome screen (`en`/`ru`/`es`).

### Changed
- Redesigned New Project Profile modal into a fixed-size 2-column layout with LoreCraft 3-axis vertical graph preview, 3 concise profile highlights, Escape-to-close, and `Screenplay` defaulting directly to `Script` mode.
- Redesigned Dialogue editor in Focus Single mode into a 2-column layout with a searchable scrollable character sidebar (scales to 100+ characters) and muted placeholder hint text.

### Fixed
- Flow mode now keeps attached `TODO` nodes grouped with their parent, shows `State` fields, and renders clean read-only `Dialogue` previews with an `Edit dialogue` jump to Single mode (no inner scrollbar).
- Sanitized Windows-forbidden filename characters (such as `:`) when generating default Save As and Export filenames.

### Security
- Hardened save temp/backup paths and copied material asset destinations against symlinks using exclusive file creation and `symlink_metadata` checks (with regression tests).

## [0.2.3] - 2026-12-24

### Added
- MCP safe defaults (`ReadOnly` default, mandatory `--root` for `comment-only` and `full` modes).
- Linux `.AppImage` packaging and `SHA256SUMS.txt` checksums in release workflow.
- Proactive external file-change detection modal (polls disk metadata every ~1.5s, blocks overwrite on Ctrl+S, Reload / Overwrite / Cancel, EN/RU/ES localized).
- 50 MiB `.lorecraft` file-size limit in `lorecraft-core`.
- `Material` asset path boundary validation rejecting traversal outside `<stem>_assets/`.
- Added orphaned-node detection warnings when deleting an `Option` leaves a downstream scene unreachable, and fixed single-step `Ctrl+Z` undo with localized status labels.
- Added smooth camera panning to newly created nodes (without clearing measured heights) and on undo/redo.

### Changed
- Tighter 3-axis layout: accurate `wing_height` / `measured_layout_heights` and closer `side_x` alignment directly beneath right wings while preserving collision-free spine spacing.
- Docs updates (`AGENTS.md`, `README.md` GitHub Discussions link, `docs/GUIDE.md`).
- Moved autosave out of the working directory into the OS user data directory with path-hashed filenames and atomic writes.

## [0.2.2] - 2026-12-22

### Added

- `Ctrl+K` / `Cmd+K` Command Palette to jump to any node or core action, also linked from `Help`.
- Next / Previous Comment review navigation in the `View` menu and Command Palette, with wrap-around.
- `View -> Minimap` toggle for a bottom-right interactive overview that hides in Focus Mode.
- Two-column Playtest v2 layout with live `Characters` state panel.
- Refreshed `Chronicle` starter preset with tracked numeric/boolean variables, a modifying `State` node, and a sample `Comment` node.

### Changed

- Crisper node card headers and selected accent stroke.
- Compact `Effects` footer: shows up to 3 canonical chips directly and collapses extras under a clickable `+N` menu.
- `lorecraft-mcp`: added `readOnlyHint`/`destructiveHint`/`idempotentHint` annotations to all 10 tools, unified the `"path"` parameter on `lorecraft_add_comment` (with legacy `"file"` fallback), fixed `Dialogue` updates to preserve `speaker_id` with explicit `dialogue_lines` replacement, and added the read-only `lorecraft_list_characters` tool.

### Fixed

- Paper theme contrast: added `Palette::on_accent` and readable labels across Welcome, Story Bible, Inspector, Playtest, and node headers.
- Orthogonal routing for converging branch edges.
- Windows CI test-directory collision (`os error 183`).

### Fixed

- Paper theme contrast: added `Palette::on_accent` and readable labels across Welcome, Story Bible, Inspector, Playtest, and node headers.
- Orthogonal routing for converging branch edges.
- Windows CI test-directory collision (`os error 183`).

### Changed

- Crisper node card headers and selected accent stroke.
- Compact `Effects` footer: shows up to 3 canonical chips directly and collapses extras under a clickable `+N` menu.
- `lorecraft-mcp`: added `readOnlyHint`/`destructiveHint`/`idempotentHint` annotations to all 10 tools, unified the `"path"` parameter on `lorecraft_add_comment` (with legacy `"file"` fallback), fixed `Dialogue` updates to preserve `speaker_id` with explicit `dialogue_lines` replacement, and added the read-only `lorecraft_list_characters` tool.

### Added

- `Ctrl+K` / `Cmd+K` Command Palette to jump to any node or core action, also linked from `Help`.
- Next / Previous Comment review navigation in the `View` menu and Command Palette, with wrap-around.
- `View -> Minimap` toggle for a bottom-right interactive overview that hides in Focus Mode.
- Two-column Playtest v2 layout with live `Characters` state panel.
- Refreshed `Chronicle` starter preset with tracked numeric/boolean variables, a modifying `State` node, and a sample `Comment` node.
