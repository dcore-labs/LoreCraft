# LoreCraft Repository Standards

## Language policy

- All code, comments, docstrings, error messages, internal logs, technical documentation, `AGENTS.md`, `README.md`, and commit messages MUST be written in English.
- User-facing strings MUST go through `assets/locales/*.json`, with English as the canonical key and fallback. `en.json` is the primary locale; `ru.json` MAY be provided as an optional translation pack.
- Existing Russian comments and strings are not required to be rewritten as part of unrelated changes.

## Architecture & layers

- LoreCraft is a single Rust crate using `eframe = "0.31"`.
- Current `src/` responsibilities include `graph` and `graph_branches` for graph data and branching; `layout` for arrangement; `export` for export; `history` for undo and redo; `storage` for persistence; `i18n` for localization; `timer` for timing; `templates` for templates; `theme` and `fonts` for presentation resources; `canvas`, `canvas_nav`, and `canvas_draw` for canvas interaction and drawing; `node_ui` for node presentation; `tree` for tree views; `properties_ui` for properties; `menu_ui` for menus; `focus` for Focus Mode; `playtest` for playtesting; `welcome` for the welcome view; `ui` for shared UI; and `app`, `app_projects`, `app_history`, and `app_actions` for application orchestration.
- New domain logic SHOULD avoid depending on `egui`, `eframe`, or `rfd`, so MVP 5.0 can cleanly extract `lorecraft-core` and add CLI, MCP, and WASM targets.

## Code quality & lints

- Rust unsafe code is forbidden by the crate lint configuration (`unsafe_code = "forbid"`).
- The product MUST remain pure Rust. JavaScript, TypeScript, Electron, and Tauri MUST NOT be introduced.
- Non-test code MUST NOT use `unwrap()`, `expect()`, or `panic!()`.
- Contributors SHOULD fix lints instead of silencing them with `#[allow]`.

## Theme & UI

- UI colors and styling MUST use tokens from `theme.rs` and `NodeKind::color()` / `header_text_color()` where applicable.
- Project state MUST be mutated through `LoreCraftProject` / `LoreCraftApp` methods.
- Changes MUST preserve keyboard UX, Focus Mode (`F11`), Reading Mode (`F10`), Playtest (`F5`/`F6`), Undo/Redo (`Ctrl+Z`/`Ctrl+Y`), and `.lorecraft` backwards compatibility through `#[serde(default)]` for newly added persisted fields.

## Tests

- Tests SHOULD assert behaviour and relationships, not magic constants.
- Bug fixes MUST include regression tests.
- Existing tests MUST NOT be deleted, weakened, or marked `#[ignore]`.

## Future MCP/CLI (MVP 5.0)

- Agent entry points (`lorecraft-cli mcp`) MUST refuse to start without both `--automation-read-root` and `--automation-write-root`.
- Agent entry points MUST refuse file access outside those roots.

## Verification

- Before completing a change, run `cargo fmt --all --check`, `cargo clippy --all-targets`, `cargo test`, and `cargo check`.
- Report `git diff --stat` and the touched files/functions without dumping full files or logs.

## Do not commit

- `lorecraft_autosave*`, `lorecraft_recent.json`, `lorecraft_prefs.json`, or scratch/agent files MUST NOT be committed.
