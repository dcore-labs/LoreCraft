# LoreCraft Godot 4 integration example

This folder contains a minimal, zero-dependency GDScript runtime for consuming a
LoreCraft story in Godot 4.

## 1. Export `Engine JSON` from LoreCraft

1. Open your project in LoreCraft.
2. Choose **Export** and select **Engine JSON** (`engine-json`), which is the
   default format for the **Game** workspace profile.
3. Save the exported JSON file in your Godot project directory (e.g. `res://LoreCraftStory.json`).

The export has this top-level shape matching the engine schema:

```json
{
  "schema_version": 1,
  "title": "My Story",
  "start_node_id": 1,
  "characters": [{ "id": 1, "name": "Alex", "age": "30", "role": "Hero" }],
  "variables": [{ "id": 1, "name": "met_guard", "kind": "bool", "default_value": "false", "description": "" }],
  "nodes": [
    {
      "id": 1,
      "kind": "dialogue",
      "title": "Opening",
      "location": "",
      "text": "",
      "dialogue_lines": [{ "speaker_id": 1, "text": "Hello!" }],
      "outputs": [{ "label": "Continue", "target_id": 2 }],
      "jump_target": 0,
      "redirect_target": 0
    }
  ]
}
```

## 2. Add the runner to Godot

1. Copy `LoreCraftRunner.gd` into your Godot project (e.g. `res://scripts/LoreCraftRunner.gd`).
2. Attach it to a Node or Control in your scene (or load it via script).
3. Connect to its signals and drive it from your UI:

```gdscript
extends Control

@onready var runner: LoreCraftRunner = $LoreCraftRunner

func _ready() -> void:
    runner.dialogue_presented.connect(_on_dialogue)
    runner.choices_presented.connect(_on_choices)
    runner.story_ended.connect(_on_story_ended)
    runner.start_story()

func _input(event: InputEvent) -> void:
    if event.is_action_pressed("ui_accept"):
        runner.advance()

func _on_dialogue(speaker: String, text: String) -> void:
    print(speaker + ": " if not speaker.is_empty() else "", text)

func _on_choices(labels: Array[String]) -> void:
    print("Choices: ", labels)
    # Example: select first choice
    # runner.choose(0)

func _on_story_ended() -> void:
    print("The End")
```

The runner loads variables into typed defaults (`bool`, `int`, `String`), follows an iterative loop with a visited-node guard against cycles (no recursion), prioritizes `redirect_target` over regular `outputs`, and tracks presented node IDs in runner state without mutating cached node text.