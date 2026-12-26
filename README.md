<p align="center">
  <img src="assets/icons/mascot.png" width="128" height="128" alt="LoreCraft mascot">
</p>

<h1 align="center">LoreCraft v0.3.2</h1>

<p align="center"><b>A minimalist offline narrative editor for games and worldbuilding.</b></p>

LoreCraft is a native desktop editor written in pure Rust by D-Core Labs. It combines 3-axis graph layout, World-Space Drawing, Material attachments, Focus v2, a read/write MCP server, and rich project tooling. Projects are saved as portable `.lorecraft` ZIP bundles that embed project data and referenced assets, with backwards-compatible loading of legacy plain-JSON files.

## Features

- **3-axis graph layout & `Show Structure`** — Organize your narrative across the Story Spine, Side Branches, and Attached / Current nodes. Toggle `Show Structure` to audit the project layout at a glance.
- **World-space `Drawing` overlay** — Press `F11` for freehand sketches anchored to parent nodes, featuring theme-adaptive ink, `Esc` to exit, and scoped `Ctrl+Z`.
- **`Material` attachments** — Attach images, storyboards, and audio files with relative `<stem>_assets/` paths and built-in `Play / Stop` audio playback.
- **`Effects` footer** — Monitor active Reading Mode, `Show Structure`, Drawing Edit, Playing Audio, and up to 3 canonical `Option` chips directly, with extras collapsed under a clickable `+N` menu.
- **Command Palette (`Ctrl+K` / `Cmd+K`)** — Jump to any node or run a core action from the keyboard; also available from `Help`.
- **Comment review navigation** — Step through comments with Next / Previous in the `View` menu or Command Palette, with wrap-around.
- **`View -> Minimap`** — Toggle a bottom-right interactive overview of the project graph; hidden in Focus Mode.
- **`Focus v2` (`F11`)** — Distraction-free `Single` & centered `Flow` chapter editing, dedicated `TitlePage` view, quick `+ Scene` / `+ Dialogue`, and Unicode/Cyrillic `Ctrl` word editing.
- **Final Draft-style `Script` mode** — US Letter paper sheet with a `Dark Paper` toggle, Fountain-compatible line flow, visual page breaks, and a clickable error highlight jump banner.
- **`Export Options` modal** — Choose the export format, filter Comments / TODOs, select a chapter range, and preview the live node count before exporting.
- **Redesigned modals and editors** — The New Project Profile modal uses a 2-column layout with a graph preview, and the Focus Dialogue editor provides a 2-column searchable character sidebar.
- **Project editing** — Undo and redo with `Ctrl+Z` and `Ctrl+Y`. Atomic saves, `.bak` backups, and crash recovery protect project files. Orthogonal routing keeps converging branch edges clean.
- **Appearance** — Choose Dark or Paper light themes and English, Russian, or Spanish (`es`) UI localization.
- **Read/write `lorecraft-mcp` & `lorecraft-cli`** — 10 MCP tools (`validate`, `stats`, `export`, plus `list_nodes`, `get_node`, `list_characters`, `add_comment`, `create_node`, `update_node`, `delete_node`) and a robust CLI for automation and validation. `lorecraft-mcp` defaults to `read-only` mode; mutating modes (`comment-only`, `full`) require an explicit `--root <dir>`.
- **Exports** — Generate clean Fountain, lossless project JSON, typed engine JSON, Markdown, or plain text.

<p align="center">
  <img src="docs/images/hero-dark.png" alt="LoreCraft Dark Theme" width="100%" />
</p>

<table>
  <tr>
    <th align="center">Paper Light Theme</th>
    <th align="center">Dialogue Focus Mode (<code>F11</code>)</th>
    <th align="center">Show Structure</th>
  </tr>
  <tr>
    <td><img src="docs/images/theme-paper.png" alt="Paper Light Theme" width="100%" /></td>
    <td><img src="docs/images/dialogue-focus.png" alt="Dialogue Focus Mode" width="100%" /></td>
    <td><img src="docs/images/show-structure.png" alt="Show Structure" width="100%" /></td>
  </tr>
</table>

## What's new in v0.3.2

- **Godot 4 integration runner** — Zero-dependency GDScript `engine-json` runner at `docs/godot/LoreCraftRunner.gd` with typed variables, iterative traversal, cycle guard, and `Option.redirect_target` priority.
- **Unity integration example** — Zero-dependency C# `engine-json` runner at `docs/unity/LoreCraftRunner.cs`, updated for revisit and `Option.redirect_target`.
- **Release CI gate** — Release builds require passing `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings` before publishing.
- **Portable `.lorecraft` bundles** — Projects save as a single ZIP bundle (`project.json` + embedded `assets/`); legacy plain-JSON `.lorecraft` files still load.

## Workspace

| Crate | Purpose |
|---|---|
| `crates/lorecraft-core` | Pure Rust domain, layout, validation, and export library |
| `crates/lorecraft-ui` | Native eframe/egui desktop app, with `lorecraft` as its default binary |
| `crates/lorecraft-cli` | Command-line validation, statistics, and export |
| `crates/lorecraft-mcp` | Read/write stdio MCP server exposing 10 tools for inspection and editing |

## Downloads and releases

Release builds are published on the [GitHub Releases page](https://github.com/dcore-labs/LoreCraft/releases).

- **Linux**: download the portable `LoreCraft-<version>-x86_64.AppImage` (includes `lorecraft`, `lorecraft-cli`, and `lorecraft-mcp`) or the `.tar.gz` archive.
- **Windows**: download the `.zip` archive.
- Verify every download against the published `SHA256SUMS.txt`.

## Community

Questions, ideas, and feedback are welcome in [GitHub Discussions](https://github.com/dcore-labs/LoreCraft/discussions).

## Quick Start

Install [Rust](https://www.rust-lang.org/tools/install), then run these commands from the workspace root.

```powershell
cargo run
cargo test --workspace
```

For detailed guidance, see the [User Guide (docs/GUIDE.md)](docs/GUIDE.md).

Use the CLI with a saved project.

```powershell
cargo run -p lorecraft-cli -- validate story.lorecraft
cargo run -p lorecraft-cli -- stats story.lorecraft --json
cargo run -p lorecraft-cli -- export story.lorecraft --format markdown --output story.md
```

Launch the MCP server as a stdio process from an MCP client. It defaults to safe `read-only` mode; mutating modes require an explicit `--root <dir>`.

```powershell
cargo run -q -p lorecraft-mcp
cargo run -q -p lorecraft-mcp -- --mode read-only --root .
cargo run -q -p lorecraft-mcp -- --mode comment-only --root .
cargo run -q -p lorecraft-mcp -- --mode full --root .
```

Note: in default `read-only` mode without `--root`, the server can read any path accessible to the user on disk. Pass `--root <dir>` to restrict access to a directory; `--root` is mandatory for write modes (`comment-only` and `full`).

## License

Copyright D-Core Labs. Licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
