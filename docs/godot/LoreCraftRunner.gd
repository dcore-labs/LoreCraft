# Minimal zero-dependency Godot 4 (GDScript) runner for LoreCraft "engine-json" exports.
# Place an exported project JSON file in your project (e.g. res://LoreCraftStory.json),
# attach this script to a Node or Control in your scene, and call start_story().

class_name LoreCraftRunner
extends Node

@export_file("*.json") var story_path: String = "res://LoreCraftStory.json"

signal dialogue_presented(speaker: String, text: String)
signal choices_presented(labels: Array[String])
signal story_ended

var project_data: Dictionary = {}
var variables: Dictionary = {} # name -> typed default value (bool, int, String)
var characters: Dictionary = {} # id (int) -> Dictionary
var nodes: Dictionary = {} # id (int) -> Dictionary
var current_node: Dictionary = {}
var current_line_index: int = 0
var text_presented: bool = false
var presented_node_ids: Array[int] = []

func start_story() -> void:
    if not load_project():
        printerr("LoreCraftRunner: failed to load project from ", story_path)
        story_ended.emit()
        return
    
    variables.clear()
    for v in project_data.get("variables", []):
        var v_name = v.get("name", "")
        var v_kind = v.get("kind", "string")
        var v_val = v.get("default_value", "")
        match v_kind:
            "bool":
                variables[v_name] = (v_val.to_lower() == "true")
            "int":
                variables[v_name] = v_val.to_int()
            _:
                variables[v_name] = v_val

    characters.clear()
    for c in project_data.get("characters", []):
        characters[int(c.get("id", 0))] = c

    nodes.clear()
    for n in project_data.get("nodes", []):
        nodes[int(n.get("id", 0))] = n

    var start_id = int(project_data.get("start_node_id", 0))
    if start_id == 0 and not nodes.is_empty():
        start_id = nodes.keys()[0]

    presented_node_ids.clear()
    goto_node(start_id)

func load_project() -> bool:
    if not FileAccess.file_exists(story_path):
        return false
    var file = FileAccess.open(story_path, FileAccess.READ)
    if not file:
        return false
    var json_text = file.get_as_text()
    var json = JSON.new()
    var error = json.parse(json_text)
    if error != OK:
        printerr("LoreCraftRunner JSON parse error: ", json.get_error_message())
        return false
    var data = json.get_data()
    if typeof(data) != TYPE_DICTIONARY:
        return false
    project_data = data
    return true

func goto_node(node_id: int) -> void:
    var visited: Array[int] = []
    var current_id = node_id

    while current_id != 0:
        if current_id in visited:
            printerr("LoreCraftRunner: cycle detected at node id ", current_id)
            current_node = {}
            story_ended.emit()
            return
        visited.append(current_id)

        if not nodes.has(current_id):
            current_node = {}
            story_ended.emit()
            return

        var node = nodes[current_id]
        var kind = node.get("kind", "")

        # Jump nodes immediately resolve to their target without stopping
        if kind == "jump":
            current_id = int(node.get("jump_target", 0))
            if current_id == 0:
                current_id = int(node.get("redirect_target", 0))
            continue

        current_node = node
        current_line_index = 0
        text_presented = false
        if not presented_node_ids.has(current_id):
            presented_node_ids.append(current_id)

        if _try_present_current():
            return
        return

    current_node = {}
    story_ended.emit()

func advance() -> void:
    if current_node.is_empty():
        story_ended.emit()
        return

    var dialogue_lines = current_node.get("dialogue_lines", [])
    if current_line_index + 1 < dialogue_lines.size():
        current_line_index += 1
        _present_line()
        return

    # Prioritize redirect_target over regular outputs (matching Playtest)
    var redirect = int(current_node.get("redirect_target", 0))
    if redirect != 0 and nodes.has(redirect):
        goto_node(redirect)
        return

    var outputs = current_node.get("outputs", [])
    if outputs.size() == 1:
        var target_id = int(outputs[0].get("target_id", 0))
        if target_id != 0:
            goto_node(target_id)
            return
    elif outputs.size() > 1:
        _show_choices(current_node)
        return

    var jump_target = int(current_node.get("jump_target", 0))
    if jump_target != 0:
        goto_node(jump_target)
        return

    current_node = {}
    story_ended.emit()

func choose(index: int) -> void:
    if current_node.is_empty():
        return
    var outputs = current_node.get("outputs", [])
    if index < 0 or index >= outputs.size():
        return
    var target_id = int(outputs[index].get("target_id", 0))
    goto_node(target_id)

func _try_present_current() -> bool:
    var visited_pass: Array[int] = []
    while not current_node.is_empty():
        var cur_id = int(current_node.get("id", 0))
        if cur_id in visited_pass:
            printerr("LoreCraftRunner: pass-through loop at node id ", cur_id)
            current_node = {}
            story_ended.emit()
            return false
        visited_pass.append(cur_id)

        var dialogue_lines = current_node.get("dialogue_lines", [])
        if dialogue_lines.size() > 0 and current_line_index < dialogue_lines.size():
            var line = dialogue_lines[current_line_index]
            var speaker_name = ""
            var speaker_id = int(line.get("speaker_id", 0))
            if speaker_id != 0 and characters.has(speaker_id):
                speaker_name = characters[speaker_id].get("name", "")
            dialogue_presented.emit(speaker_name, line.get("text", ""))
            return true

        var text = current_node.get("text", "")
        if not text.is_empty() and not text_presented:
            text_presented = true
            dialogue_presented.emit("", text)
            return true

        var redirect = int(current_node.get("redirect_target", 0))
        if redirect != 0 and nodes.has(redirect):
            current_node = nodes[redirect]
            current_line_index = 0
            text_presented = false
            if not presented_node_ids.has(redirect):
                presented_node_ids.append(redirect)
            continue

        var outputs = current_node.get("outputs", [])
        if outputs.size() > 1:
            _show_choices(current_node)
            return true
        elif outputs.size() == 1:
            var target_id = int(outputs[0].get("target_id", 0))
            if target_id != 0 and nodes.has(target_id):
                current_node = nodes[target_id]
                current_line_index = 0
                text_presented = false
                if not presented_node_ids.has(target_id):
                    presented_node_ids.append(target_id)
                continue

        var jump_target = int(current_node.get("jump_target", 0))
        if jump_target != 0 and nodes.has(jump_target):
            current_node = nodes[jump_target]
            current_line_index = 0
            text_presented = false
            if not presented_node_ids.has(jump_target):
                presented_node_ids.append(jump_target)
            continue

        current_node = {}
        story_ended.emit()
        return false
    return false

func _present_line() -> void:
    var dialogue_lines = current_node.get("dialogue_lines", [])
    if current_line_index < dialogue_lines.size():
        var line = dialogue_lines[current_line_index]
        var speaker_name = ""
        var speaker_id = int(line.get("speaker_id", 0))
        if speaker_id != 0 and characters.has(speaker_id):
            speaker_name = characters[speaker_id].get("name", "")
        dialogue_presented.emit(speaker_name, line.get("text", ""))
        return

    var text = current_node.get("text", "")
    if not text.is_empty() and not text_presented:
        text_presented = true
        dialogue_presented.emit("", text)
        return

    var redirect = int(current_node.get("redirect_target", 0))
    if redirect != 0:
        goto_node(redirect)
        return

    var outputs = current_node.get("outputs", [])
    if outputs.size() > 1:
        _show_choices(current_node)
    else:
        advance()

func _show_choices(node: Dictionary) -> void:
    var labels: Array[String] = []
    for output in node.get("outputs", []):
        var lbl = output.get("label", "")
        if lbl.is_empty():
            lbl = "Continue"
        labels.append(lbl)
    choices_presented.emit(labels)