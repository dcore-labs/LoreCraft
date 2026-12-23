# LoreCraft Guide

LoreCraft is a pure-Rust, offline narrative editor for game writers and worldbuilders. Projects are stored as readable `.lorecraft` JSON files.

## Downloading release builds

Prebuilt archives are available on the [GitHub Releases page](https://github.com/dcore-labs/LoreCraft/releases).

- **Linux**: download `LoreCraft-<version>-x86_64.AppImage` (a portable AppImage bundling `lorecraft`, `lorecraft-cli`, and `lorecraft-mcp`) or the `.tar.gz` archive.
- **Windows**: download the `.zip` archive.
- Verify downloads against `SHA256SUMS.txt`.

## Quick start and core workflow

1. Install [Rust](https://www.rust-lang.org/tools/install) and run `cargo run` from the workspace root.
2. Create or open a project. Every story starts with a `TitlePage`.
3. Build the main narrative in order: `TitlePage` -> `Chapter` -> `Scene` -> `Dialogue`, `Choice`, or `Quest`.
4. Use `Choice` options to route the story, add side content when needed, and attach notes or media to any node.
5. Save with `Ctrl+S`. Undo and redo with `Ctrl+Z` and `Ctrl+Y`.
6. Press `Ctrl+K` (or `Cmd+K` on macOS) to open the Command Palette and jump to any node or core action.

## The 3-axis model

LoreCraft organizes content along three axes:

- **Story Spine** — the main narrative flow. `Chapter`, `Scene`, and `Dialogue` nodes sit here, together with inline `Choice` nodes and their primary `Option`.
- **Side Branches** — optional branches hanging off the spine for gameplay, lore, or alternate routes.
- **Attached / Current** — nodes anchored to a parent: `Comment`, `Material`, and `Drawing`. They annotate or illustrate the selected node without changing the spine.

## Show Structure

Toggle **Show Structure** to reveal the project's organization across the three axes at a glance, making it easy to audit the spine and spot detached branches or annotations.

<!-- Screenshot reminder: add docs/images/show-structure.png and embed it here once captured. -->

## Drawing overlay

`Drawing` nodes open a world-space ink overlay.

- Press `F11` to enter the drawing overlay and `Esc` to leave it.
- Ink is theme-adaptive, so drawings remain legible in both Dark and Paper light themes.
- Undo/redo (`Ctrl+Z` / `Ctrl+Y`) works within the overlay.

## Material

`Material` nodes attach external files to a node.

- Store assets in a sibling `<stem>_assets/` directory next to the project file (for example, `story_assets/` for `story.lorecraft`), and reference them with relative paths.
- Audio materials can be played directly from the editor using the built-in player.

## Canvas navigation

- **Command Palette** (`Ctrl+K` / `Cmd+K`): jump to any node or run a core action; also linked from `Help`.
- **Comment review**: use Next / Previous Comment from the `View` menu or Command Palette to step through comments with wrap-around.
- **Minimap**: toggle `View -> Minimap` for a bottom-right interactive overview of the project graph. The minimap hides in Focus Mode.

## Effects footer

The status footer shows active modes, the canonical route of the current node, and which audio material is currently playing. It displays up to 3 canonical `Option` chips directly and collapses extras under a clickable `+N` menu.

## Playtest and Reading Mode

- **Playtest** (`F5`, with `F6` for the secondary playtest action) simulates the story from the current choice points.
- **Reading Mode** (`F10`) presents the narrative as a clean, distraction-free script.

## Command-line interface (`lorecraft-cli`)

Run from the workspace root with `cargo run -p lorecraft-cli -- <command>`, or use the built binary.

```text
lorecraft-cli validate <file.lorecraft> [--json]
lorecraft-cli stats <file.lorecraft> [--json]
lorecraft-cli export <file.lorecraft> --format <fountain|json|engine-json|markdown|txt> [--output <path>]
```

- `validate` reports structural diagnostics and exits non-zero when the project has errors.
- `stats` reports word count, character count, chapter count, and nodes by kind.
- `export` writes or prints the project in the selected format.

## Model Context Protocol (MCP) server (`lorecraft-mcp`)

`lorecraft-mcp` is a stdio MCP server for interacting with LoreCraft projects. Launch it from an MCP client:

```text
cargo run -q -p lorecraft-mcp -- [--mode read-only|comment-only|full] [--root <dir>]
```

### Access Modes (`--mode`)

- `read-only` (default): Exposes 6 read-only inspection and export tools. Works with or without `--root`.
- `comment-only`: Exposes 7 tools (reading tools plus `lorecraft_add_comment`), restricting structural mutations. Requires an explicit `--root <dir>`.
- `full`: Exposes all 10 tools (reading, commenting, and node creation/updates/deletion). Requires an explicit `--root <dir>`.

Mutating modes (`comment-only` and `full`) refuse to start without `--root <dir>` and exit with a clear error message.

### Root Directory Restrictions (`--root`)

All file paths provided to tools are validated against the configured root directory when `--root <dir>` is present. Relative paths are resolved within the root, and attempts to access files outside the root directory (via traversal like `..` or absolute paths) are rejected with a clean JSON-RPC error.

### Exposed Tools

- `lorecraft_validate` — Validate a LoreCraft project and return diagnostics.
- `lorecraft_stats` — Return statistics for a LoreCraft project.
- `lorecraft_export` — Export a LoreCraft project as text in one of `fountain`, `json`, `engine-json`, `markdown`, or `txt`.
- `lorecraft_list_nodes` — Return a compact JSON list of nodes in a LoreCraft project.
- `lorecraft_get_node` — Return full details for a single node by node ID, including metadata and notes when present.
- `lorecraft_list_characters` — Return the Story Bible characters of a LoreCraft project (read-only).
- `lorecraft_add_comment` — Attach a comment node to a parent node, validate, and save atomically. Uses the standard `path` parameter (legacy `file` is still accepted as a fallback).
- `lorecraft_create_node` — Create a new node, validate, and save atomically.
- `lorecraft_update_node` — Update an existing node, validate, and save atomically. Supports the optional `dialogue_lines` array (`[{ "speaker_id": number | null, "text": string }]`) to replace all lines on a `Dialogue` node; when omitted, updating `body`/`content` edits the last dialogue line in place and preserves its `speaker_id`.
- `lorecraft_delete_node` — Remove a node by node ID, validate, and save atomically.
