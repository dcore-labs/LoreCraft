// Minimal zero-dependency Unity example for LoreCraft "engine-json" exports.
// Put the exported JSON in Assets/Resources/LoreCraftStory.json, attach this
// component to a GameObject, and call StartStory() from your UI code.

using System;
using System.Collections.Generic;
using UnityEngine;

[Serializable]
public class EngineVariable
{
    public long id;
    public string name;
    public string kind;
    public string default_value;
    public string description;
}

[Serializable]
public class EngineProject
{
    public int schema_version;
    public string title;
    public long start_node_id;
    public EngineCharacter[] characters;
    public EngineVariable[] variables;
    public EngineNode[] nodes;
}

[Serializable]
public class EngineCharacter
{
    public long id;
    public string name;
    public string age;
    public string role;
}

[Serializable]
public class EngineDialogueLine
{
    public long speaker_id;
    public string text;
}

[Serializable]
public class EngineOutput
{
    public string label;
    public long target_id;
}

[Serializable]
public class EngineNode
{
    public long id;
    public string kind;
    public string title;
    public string location;
    public string text;
    public EngineDialogueLine[] dialogue_lines;
    public EngineOutput[] outputs;
    public long jump_target;
    public long redirect_target;
}

public class LoreCraftRunner : MonoBehaviour
{
    [Tooltip("Path under Assets/Resources without the .json extension.")]
    public string resourceName = "LoreCraftStory";

    public event Action<string, string> OnDialogue; // speaker name, line text
    public event Action<string> OnChoices;          // newline-separated labels
    public event Action OnStoryEnd;

    private EngineProject project;
    private EngineNode current;
    private int lineIndex;
    private bool textPresented;
    private readonly Dictionary<long, EngineCharacter> characters = new Dictionary<long, EngineCharacter>();
    private readonly Dictionary<long, EngineNode> nodes = new Dictionary<long, EngineNode>();

    public void StartStory()
    {
        LoadProject();
        if (project == null || project.start_node_id == 0)
        {
            Debug.LogError("LoreCraftRunner: missing project or start node.");
            return;
        }
        GoToNode(project.start_node_id);
    }

    public void LoadProject()
    {
        var asset = Resources.Load<TextAsset>(resourceName);
        if (asset == null)
        {
            Debug.LogError("LoreCraftRunner: Resources/" + resourceName + ".json not found.");
            project = null;
            return;
        }
        project = JsonUtility.FromJson<EngineProject>(asset.text);
        characters.Clear();
        nodes.Clear();
        foreach (var c in project.characters ?? Array.Empty<EngineCharacter>()) characters[c.id] = c;
        foreach (var n in project.nodes ?? Array.Empty<EngineNode>()) nodes[n.id] = n;
    }

    // Jump to a node, follow Jump nodes, and show its first dialogue/choice.
    public void GoToNode(long nodeId)
    {
        for (int guard = 0; guard < 1024; guard++)
        {
            if (nodeId == 0 || !nodes.TryGetValue(nodeId, out current))
            {
                current = null;
                OnStoryEnd?.Invoke();
                return;
            }
            if (current.kind == "jump")
            {
                nodeId = current.jump_target != 0 ? current.jump_target : current.redirect_target;
                continue;
            }
            lineIndex = 0;
            textPresented = false;
            if (TryPresentOrAdvance()) return;
            return;
        }
        Debug.LogError("LoreCraftRunner: jump loop detected at node " + nodeId);
    }

    // Step through dialogue lines, then continue to the next node.
    public void Advance()
    {
        if (current == null) return;
        if (lineIndex + 1 < LineCount(current))
        {
            lineIndex++;
            PresentLine();
            return;
        }
        if (current.redirect_target != 0 && nodes.TryGetValue(current.redirect_target, out var redirectNode))
        {
            GoToNode(current.redirect_target);
            return;
        }
        if (current.outputs != null && current.outputs.Length == 1 && current.outputs[0].target_id != 0)
        {
            GoToNode(current.outputs[0].target_id);
            return;
        }
        if (current.outputs != null && current.outputs.Length > 1)
        {
            ShowChoices(current);
            return;
        }
        long nextId = current.jump_target != 0 ? current.jump_target : current.redirect_target;
        if (nextId != 0) GoToNode(nextId);
        else
        {
            current = null;
            OnStoryEnd?.Invoke();
        }
    }

    // Pick an output from the current Choice/branching node.
    public void Choose(int index)
    {
        if (current == null || current.outputs == null || index < 0 || index >= current.outputs.Length) return;
        GoToNode(current.outputs[index].target_id);
    }

    private bool TryPresentOrAdvance()
    {
        var visited = new HashSet<long>();
        while (current != null)
        {
            if (!visited.Add(current.id))
            {
                Debug.LogError("LoreCraftRunner: node loop or empty pass-through chain detected at node " + current.id);
                current = null;
                OnStoryEnd?.Invoke();
                return false;
            }

            var lines = current.dialogue_lines;
            if (lines != null && lineIndex < lines.Length)
            {
                var line = lines[lineIndex];
                string speaker = line.speaker_id != 0 && characters.TryGetValue(line.speaker_id, out var c) ? c.name : "";
                OnDialogue?.Invoke(speaker, line.text);
                return true;
            }
            if (!string.IsNullOrEmpty(current.text) && !textPresented)
            {
                textPresented = true;
                OnDialogue?.Invoke("", current.text);
                return true;
            }
            if (current.redirect_target != 0 && nodes.TryGetValue(current.redirect_target, out var redirect))
            {
                current = redirect;
                lineIndex = 0;
                textPresented = false;
                continue;
            }
            if (current.outputs != null && current.outputs.Length > 1)
            {
                ShowChoices(current);
                return true;
            }
            if (current.outputs != null && current.outputs.Length == 1 && current.outputs[0].target_id != 0)
            {
                if (nodes.TryGetValue(current.outputs[0].target_id, out var next))
                {
                    current = next;
                    lineIndex = 0;
                    textPresented = false;
                    continue;
                }
            }
            long nextId = current.jump_target != 0 ? current.jump_target : current.redirect_target;
            if (nextId != 0 && nodes.TryGetValue(nextId, out var nextNode))
            {
                current = nextNode;
                lineIndex = 0;
                continue;
            }
            current = null;
            OnStoryEnd?.Invoke();
            return false;
        }
        return false;
    }

    private void PresentLine()
    {
        if (current == null) return;
        var lines = current.dialogue_lines;
        if (lines != null && lineIndex < lines.Length)
        {
            var line = lines[lineIndex];
            string speaker = line.speaker_id != 0 && characters.TryGetValue(line.speaker_id, out var c) ? c.name : "";
            OnDialogue?.Invoke(speaker, line.text);
            return;
        }
        if (!string.IsNullOrEmpty(current.text) && !textPresented)
        {
            textPresented = true;
            OnDialogue?.Invoke("", current.text);
            return;
        }
        if (current.redirect_target != 0)
        {
            GoToNode(current.redirect_target);
            return;
        }
        if (current.outputs != null && current.outputs.Length > 1) ShowChoices(current);
        else Advance();
    }

    private void ShowChoices(EngineNode node)
    {
        var labels = new List<string>();
        foreach (var output in node.outputs)
            labels.Add(string.IsNullOrEmpty(output.label) ? "Continue" : output.label);
        OnChoices?.Invoke(string.Join("\n", labels));
    }

    private int LineCount(EngineNode node)
    {
        if (node.dialogue_lines != null && node.dialogue_lines.Length > 0) return node.dialogue_lines.Length;
        return string.IsNullOrEmpty(node.text) ? 0 : 1;
    }
}
