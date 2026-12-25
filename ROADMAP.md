# LoreCraft Roadmap

## Stage 1 — Core Anti-Block Editor (Done)
- [x] Pure Rust native desktop window (`eframe` / `egui`) with cozy dark theme
- [x] Embedded Cyrillic-ready monospace fonts (`JetBrains Mono`, `PT Mono`, `Courier Prime`)
- [x] `Skeleton` (`Каркас`) quick-insert template
- [x] `5-Min Sprint` mode with `Backspace` and `Delete` lock
- [x] Live word count and estimated reading time

## Stage 2 — ArtCraft Shell & Vertical Graph (Done)
- [x] VectorCraft-inspired dark UI shell (top menu, document tabs, right Properties inspector)
- [x] `.lorecraft` JSON project format, recent files, and quick-start presets
- [x] Vertical top-to-bottom node graph (`Scene`, `Quest`, `Dialogue`, `Lore`) with inline node editing
- [x] Cycle-safe navigation tree, `Space + LMB` canvas panning, and cursor-centered zoom
- [x] Untitled project workflow (`Без имени`), dirty-state tracking (`*`), and unsaved-changes guard

## Stage 3 — Writer Workflow & 1.0 Polish (In Progress)
- [x] `Edit -> Preferences` with persistent `EN / RU` localization and font selection
- [x] Smart `Skeleton` templates tailored for all 4 node types
- [x] Project export to `.md`, `.txt`, and `.fountain`
- [x] Focus Mode (expand active node to full screen for long scenes & sprints)
- [x] Built-in Branch Playtester (click through dialogue/quest choices as a player)
- [ ] Cross-platform testing & standalone release builds (Windows, Linux, macOS)
