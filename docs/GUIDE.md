# LoreCraft Guide

LoreCraft is a pure-Rust, offline narrative editor for game writers and worldbuilders. Projects are stored as readable `.lorecraft` JSON files.

## Quick start and core workflow

1. Install [Rust](https://www.rust-lang.org/tools/install) and run `cargo run` from the workspace root.
2. Create or open a project. Every story starts with a `TitlePage`.
3. Build the main narrative in order: `TitlePage` -> `Chapter` -> `Scene` -> `Dialogue`, `Choice`, or `Quest`.
4. Use `Choice` options to route the story, add side content when needed, and attach notes or media to any node.
5. Save with `Ctrl+S`. Undo and redo with `Ctrl+Z` and `Ctrl+Y`.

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

## Effects footer

The status footer shows active modes, the canonical route of the current node, and which audio material is currently playing.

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

## Read-only MCP server (`lorecraft-mcp`)

`lorecraft-mcp` is a read-only stdio MCP server. Launch it from an MCP client:

```text
cargo run -q -p lorecraft-mcp
```

It exposes three read-only tools:

- `lorecraft_validate` — validates a project and returns diagnostics.
- `lorecraft_stats` — returns project statistics.
- `lorecraft_export` — exports a project as text in one of `fountain`, `json`, `engine-json`, `markdown`, or `txt`.
