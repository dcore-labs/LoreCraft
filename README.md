[Русский](README.ru.md)

<p align="center">
  <img src="assets/icons/mascot.png" width="128" height="128" alt="LoreCraft mascot: sea-blue dragon">
</p>

<h1 align="center">LoreCraft</h1>

<p align="center">
  <b>Offline narrative workshop for game scripts, quests, dialogues and lore, built in pure Rust.</b>
</p>

<p align="center">
  Native desktop tool without Electron, web engines, or built-in AI — crafted to defeat the blank-page fear.
</p>

<p align="center">
  <img alt="Status: alpha" src="https://img.shields.io/badge/status-alpha-0080FF?style=flat-square">
  <img alt="Written in pure Rust" src="https://img.shields.io/badge/pure-Rust-b83a24?style=flat-square&logo=rust&logoColor=white">
  <img alt="Platform: Windows" src="https://img.shields.io/badge/platform-Windows-555555?style=flat-square">
  <img alt="Offline-first" src="https://img.shields.io/badge/offline-100%25-00C49A?style=flat-square">
</p>

<p align="center">
  <a href="#overview">Overview</a> ·
  <a href="#why-lorecraft">Why LoreCraft</a> ·
  <a href="#controls">Controls</a> ·
  <a href="#quick-start">Quick Start</a> ·
  <a href="#roadmap">Roadmap</a> ·
  <a href="#fonts-and-stack">Fonts & Stack</a> ·
  <a href="#license">License</a>
</p>

<br>

<p align="center">
  <img src="docs/images/editor.png" alt="LoreCraft: vertical scene graph and properties inspector" width="100%">
  <br><sub><b>LoreCraft</b>: vertical scene graph top-to-bottom, navigation tree and properties inspector</sub>
</p>

> [!NOTE]
> **Built to write, not to fight the interface.** No subscriptions, clouds, or distracting AI — just your world, a fast canvas, and hard tools against writer's block.

## Overview

<table>
<tr>
<td width="50%" valign="top">
  <img src="docs/images/welcome.png" alt="LoreCraft welcome screen with recent files and quick start" width="100%">
  <p align="center"><sub><b>Quick Start</b>: work without forced saves (<code>Untitled*</code>) and ready-made presets</sub></p>
</td>
<td width="50%" valign="top">
  <img src="docs/images/sprint.png" alt="Sprint 5 min mode and Skeleton template" width="100%">
  <p align="center"><sub><b>Anti-Block</b>: "Skeleton" and "Sprint 5 min" templates with <code>Backspace</code> and <code>Delete</code> disabled</sub></p>
</td>
</tr>
</table>

## Why LoreCraft

- **Vertical top-to-bottom flow.** Nodes (**Scene**, **Quest**, **Dialogue**, **Lore**) read like a scroll, and the `+ Branch` button instantly creates a linked child node without wrestling with arrows.
- **Against blank-page fear.** The **"Skeleton"** button instantly gives support for a scene, and **"Sprint 5 min"** physically disables text deletion to switch off the inner critic.
- **Instant native.** Written in pure Rust (`eframe` / `egui`). Builds into a single self-contained `.exe` ~10–15 MB with embedded fonts.
- **Open `.lorecraft` format.** Projects are stored in readable JSON, supports change tracking (`*`) and protection against accidental closure.
- **Comfortable typography.** Embedded three free monospaced fonts with Cyrillic support: `JetBrains Mono`, `PT Mono`, and `Courier Prime`.

## Controls

| Action | Hotkey / Mouse |
|---|---|
| Move canvas | `Space + LMB` (or middle/right mouse button) |
| Zoom | `Mouse wheel` |
| Save project | `Ctrl + S` |
| Cancel wire drag | `Esc` |
| Focus mode (fullscreen node) | `F11` |

## Quick Start

Requires installed [Rust](https://www.rust-lang.org/tools/install).

```powershell
# Clone and run in development mode
git clone [https://github.com/YOUR_NICK/lorecraft](https://github.com/YOUR_NICK/lorecraft)
cd lorecraft
cargo run

# Build a quick self-contained .exe (target\release\lorecraft.exe)
cargo build --release
```

## Roadmap

- [x] **Phase 1:** Basic editor, fonts, "Skeleton", "Sprint 5 min", word counter
- [x] **Phase 2:** ArtCraft / VectorCraft shell, `.lorecraft` format, vertical graph, and unsaved-work protection
- [x] **Phase 3:** Focus mode (node fullscreen), smart "Skeleton" for 4 types, export to `.md` / `.txt` / `.fountain`, and branch mini-playtesting

## Fonts & Stack

- **GUI Engine:** `eframe` / `egui`
- **Format and Dialogs:** `serde`, `serde_json`, `rfd`, `image`
- **Embedded Fonts (SIL OFL 1.1):** `JetBrains Mono`, `PT Mono`, `Courier Prime`

## License

Licensed under the MIT License. See LICENSE-MIT file for details.
