[Русский](README.ru.md)

<p align="center">
  <img src="assets/icons/mascot.png" width="128" height="128" alt="LoreCraft mascot">
</p>

<h1 align="center">LoreCraft v0.1.0</h1>

<p align="center"><b>A minimalist offline narrative editor for games and worldbuilding.</b></p>

LoreCraft is a native desktop editor written in pure Rust by D-Core Labs. MVP 5.0 Core brings story planning, dialogue writing, and branching playtests into a local workspace. Projects are saved as readable `.lorecraft` JSON files.

## Features

- **Story canvas** — A vertical story spine with parallel Chapter acts under a Title Page. Nodes include Title Page, Chapter, Scene, Dialogue, Choice, Option, State, Quest, Jump, End, and TODO.
- **Dialogue and branching** — Edit full dialogue lines inline or use the script Focus Mode (`F11`). Choice options support Merge and Branch behavior with `redirect_target`.
- **Writing views** — Attach Lore, Gameplay, and Reference wings to nodes. Use Reading Mode (`F10`), the flat Tree outline with search, collapse, and rename (`F2`), and the Story Bible.
- **Characters and playtesting** — Maintain character records with a 16×16 pixel icon editor. Playtest v2 supports `F5` and `F6`.
- **Project editing** — Undo and redo with `Ctrl+Z` and `Ctrl+Y`. Atomic saves, `.bak` backups, and crash recovery protect project files.
- **Appearance** — Choose Dark or Paper light themes and English or Russian UI localization.
- **Exports** — Generate clean Fountain, lossless project JSON, typed engine JSON, Markdown, or plain text.

<p align="center">
  <img src="docs/images/hero-dark.png" alt="LoreCraft Dark Theme" width="100%" />
</p>

<table>
  <tr>
    <th align="center">Paper Light Theme</th>
    <th align="center">Dialogue Focus Mode (<code>F11</code>)</th>
    <th align="center">Playtest v2 (<code>F5</code>)</th>
  </tr>
  <tr>
    <td><img src="docs/images/theme-paper.png" alt="Paper Light Theme" width="100%" /></td>
    <td><img src="docs/images/dialogue-focus.png" alt="Dialogue Focus Mode" width="100%" /></td>
    <td><img src="docs/images/playtest.png" alt="Playtest v2" width="100%" /></td>
  </tr>
</table>
## Workspace

| Crate | Purpose |
|---|---|
| `crates/lorecraft-core` | Pure Rust domain, layout, validation, and export library |
| `crates/lorecraft-ui` | Native eframe/egui desktop app, with `lorecraft` as its default binary |
| `crates/lorecraft-cli` | Command-line validation, statistics, and export |
| `crates/lorecraft-mcp` | Read-only stdio MCP server exposing `lorecraft_validate`, `lorecraft_stats`, and `lorecraft_export` |

## Quick Start

Install [Rust](https://www.rust-lang.org/tools/install), then run these commands from the workspace root.

```powershell
cargo run
cargo test --workspace
```

Use the CLI with a saved project.

```powershell
cargo run -p lorecraft-cli -- validate story.lorecraft
cargo run -p lorecraft-cli -- stats story.lorecraft --json
cargo run -p lorecraft-cli -- export story.lorecraft --format markdown --output story.md
```

Launch the MCP server as a stdio process from an MCP client.

```powershell
cargo run -q -p lorecraft-mcp
```

## Roadmap

- **0.2.0** — Planned media and annotation nodes for Image, Drawing, and Comment.
- **LoreHarness** — A future companion tool.

## License

Copyright D-Core Labs. Licensed under [MIT](LICENSE-MIT) OR [Apache-2.0](LICENSE-APACHE).
