[Русский](README.ru.md)

<p align="center">
  <img src="assets/icons/mascot.png" width="128" height="128" alt="LoreCraft mascot: sea-blue dragon">
</p>

<h1 align="center">LoreCraft MVP 3.0</h1>

<p align="center"><b>Offline narrative workshop for game stories, quests, dialogue and worldbuilding.</b></p>

LoreCraft is a native desktop editor built with Rust, `eframe` and `egui`. It stores projects as readable `.lorecraft` JSON files and works offline.

## How the editor works

The canvas arranges scenes as a vertical, Git-like story spine. Attach optional wings to a node to keep related writing nearby: **Lore** on the left, **Reference** on the left, and **Gameplay** on the right. Each wing can be edited or hidden independently.

The **Tree** provides a Godot-style hierarchy with a text filter, context actions and a **Create Node** modal. New branches can be Scene, Quest, Dialogue or End. Click a tree row to select the node and center it on the canvas.

**Reading Mode** focuses the main narrative and hides side branches and gameplay/reference wings. **Focus Mode (`F11`)** opens the selected node in a distraction-reduced writing view, with a writing skeleton and optional five-minute sprint.

Start **Branch Playtest** from the top menu to follow choices through the story graph. Undo and redo are available with `Ctrl+Z` and `Ctrl+Y`; `Ctrl+S` saves the project. LoreCraft keeps an autosave recovery draft and protects unsaved projects when closing. Export the project to Markdown (`.md`), Fountain (`.fountain`) or plain text (`.txt`).

## Philosophy and colors

LoreCraft keeps the main plot readable from top to bottom while letting world notes, references and mechanics sit beside the scene where they matter. Color makes node roles easy to scan: Scene is blue, Quest is teal, Dialogue is violet, Lore is amber, and End is light. Wings use the matching amber for Lore, slate gray for Reference, and teal for Gameplay.

## Controls

| Action | Control |
|---|---|
| Pan canvas | Middle or right mouse button, or `Space` + left mouse button |
| Zoom | Mouse wheel (`20%`–`200%`) |
| Edit a node | Click or double-click, then use the Inspector |
| Focus Mode | `F11` |
| Save / undo / redo | `Ctrl+S` / `Ctrl+Z` / `Ctrl+Y` |

## Quick Start

Requires [Rust](https://www.rust-lang.org/tools/install).

```powershell
git clone https://github.com/YOUR_NICK/lorecraft
cd lorecraft
cargo run

# Build a release executable
cargo build --release
```

## Roadmap

### MVP 4.0

- **Characters and State:** reusable character records and story state tracking.
- **Chapters and Acts:** group the story spine into larger narrative sections.
- **Interactive dialogue:** richer dialogue trees with conditions and choices.

## Fonts and stack

- GUI: `eframe` / `egui`
- Project format and dialogs: `serde`, `serde_json`, `rfd`, `image`
- Embedded fonts: JetBrains Mono, PT Mono and Courier Prime (SIL OFL 1.1)

## License

MIT. See [LICENSE-MIT](LICENSE-MIT).
