# LoreCraft Repository Standards

## Language policy

- All code, comments, docstrings, error messages, internal logs, technical documentation, `AGENTS.md`, `README.md`, and commit messages MUST be written in English.
- User-facing strings MUST go through `assets/locales/*.json`, with English as the canonical key and fallback. `en.json` is the primary locale.
- Russian text is permitted only in `assets/locales/ru.json` as the optional translation pack.
- Existing Russian comments and strings are not required to be rewritten as part of unrelated changes.

## Architecture & layers

- LoreCraft is a Cargo workspace with four crates:
  - `crates/lorecraft-core` — pure Rust domain logic, layout, validation, reports, storage, and export. It MUST NOT depend on `egui`, `eframe`, or `rfd`.
  - `crates/lorecraft-ui` — native `eframe`/`egui` desktop app (default binary `lorecraft`), depending on `lorecraft-core`.
  - `crates/lorecraft-cli` — command-line `validate`, `stats`, and `export`.
  - `crates/lorecraft-mcp` — stdio MCP server exposing 10 tools across three access modes: `--mode read-only` (6 read-only tools: `lorecraft_validate`, `lorecraft_stats`, `lorecraft_export`, `lorecraft_list_nodes`, `lorecraft_get_node`, `lorecraft_list_characters`), `--mode comment-only` (7 tools: read-only set plus `lorecraft_add_comment`; requires `--root`), and `--mode full` (10 tools: comment-only set plus `lorecraft_create_node`, `lorecraft_update_node`, `lorecraft_delete_node`; requires `--root`). The default mode is `ReadOnly`, and mutating modes MUST be launched with an explicit `--root <dir>`.
- New domain logic SHOULD live in `lorecraft-core` so it stays independent of UI frameworks and reusable by the CLI, MCP server, and future WASM targets.

## Code quality & lints

- Rust unsafe code is forbidden by the workspace lint configuration (`unsafe_code = "forbid"`).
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

## Future automation entry points

- Any automation entry point that accepts filesystem roots MUST refuse to operate outside its configured read/write roots.

## MCP server defaults

- `lorecraft-mcp` MUST default to `AccessMode::ReadOnly`.
- Mutating modes (`comment-only` and `full`) MUST require an explicit `--root <dir>` flag; the server MUST exit with a clear error when `--root` is missing.
- `read-only` mode MUST work both with and without `--root`.
- The server exposes all 10 tools under `full`, 7 under `comment-only`, and 6 under `read-only`.

## Verification

- Before completing a change, run `cargo fmt --all --check`, `cargo check --workspace`, `cargo clippy --workspace --all-targets`, and `cargo test --workspace`.
- Report `git diff --stat` and the touched files/functions without dumping full files or logs.

## Do not commit

- `lorecraft_autosave*`, `lorecraft_recent.json`, `lorecraft_prefs.json`, or scratch/agent files MUST NOT be committed.
