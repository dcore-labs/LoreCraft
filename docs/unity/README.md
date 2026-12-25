# LoreCraft Unity integration example

This folder contains a minimal, zero-dependency runtime example for consuming a
LoreCraft story in Unity.

## 1. Export `Engine JSON` from LoreCraft

1. Open your project in LoreCraft.
2. Choose **Export** and select **Engine JSON** (`engine-json`), which is the
   default format for the **Game** workspace profile.
3. Save the exported file.

The export has this top-level shape:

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

Node `kind` values are lowercase snake_case (`"scene"`, `"dialogue"`,
`"choice"`, `"option"`, `"end"`, `"jump"`, etc.). `Jump` nodes carry their
destination in `jump_target`; other nodes use `outputs` to link onward.

## 2. Add the runner to Unity

1. Copy `LoreCraftRunner.cs` into your Unity project, for example under
   `Assets/Scripts/`.
2. Copy the exported file to `Assets/Resources/LoreCraftStory.json` (or change
   `resourceName` on the component to match another file name in `Resources`).
3. Attach `LoreCraftRunner` to any GameObject.
4. Subscribe to its callbacks and drive it from your UI:

```csharp
var runner = gameObject.AddComponent<LoreCraftRunner>();
runner.OnDialogue += (speaker, text) => Debug.Log($"{speaker}: {text}");
runner.OnChoices += labels => Debug.Log("Choices:\n" + labels);
runner.OnStoryEnd += () => Debug.Log("The End");
runner.StartStory();

// On the player's "Next" input:
runner.Advance();

// When the player picks the nth displayed choice:
runner.Choose(n);
```

`StartStory()` loads the JSON, looks up `start_node_id`, and shows the first
beat. `Advance()` moves through `dialogue_lines` and follows single outputs.
`Choose(index)` follows a selected output target. The runner is intentionally
small and has no external package dependencies.
