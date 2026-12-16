use rfd::FileDialog;
use std::collections::HashSet;
use std::fs::write;

pub fn export_project_dialog(
    project: &crate::graph::LoreCraftProject,
) -> Option<Result<String, String>> {
    let file_dialog = FileDialog::new()
        .set_title("Сохранить проект")
        .add_filter("Markdown", &["md"])
        .add_filter("Fountain", &["fountain"])
        .add_filter("Text", &["txt"])
        .set_file_name(format!("{}.md", project.project_name));

    match file_dialog.save_file() {
        Some(path) => {
            let extension = path.extension().and_then(|s| s.to_str()).unwrap_or("md");
            let filename = path.to_string_lossy().to_string();

            let text = generate_export_text(project, extension)?;

            match write(&filename, &text) {
                Ok(_) => Some(Ok(filename)),
                Err(e) => Some(Err(format!("Ошибка записи файла: {}", e))),
            }
        }
        None => None,
    }
}

fn generate_export_text(
    project: &crate::graph::LoreCraftProject,
    extension: &str,
) -> Option<String> {
    let mut visited = HashSet::new();
    let mut order = Vec::new();

    // Найти корневые узлы (без входящих связей)
    let roots: Vec<u64> = project
        .nodes
        .iter()
        .filter(|node| {
            !project.nodes.iter().any(|other| {
                if other.id == node.id {
                    return false;
                }
                other
                    .outputs
                    .iter()
                    .any(|port| port.target == Some(node.id))
            })
        })
        .map(|n| n.id)
        .collect();

    // DFS для обхода связных компонентов
    for &root_id in &roots {
        if !visited.contains(&root_id) {
            let mut stack = vec![root_id];
            while let Some(current_id) = stack.pop() {
                if visited.contains(&current_id) {
                    continue;
                }
                visited.insert(current_id);
                order.push(current_id);

                if let Some(node) = project.node(current_id) {
                    for port in &node.outputs {
                        if let Some(target) = port.target {
                            if !visited.contains(&target) {
                                stack.push(target);
                            }
                        }
                    }
                }
            }
        }
    }

    // Добавить несвязанные узлы в конце
    for node in &project.nodes {
        if !visited.contains(&node.id) {
            visited.insert(node.id);
            order.push(node.id);
        }
    }

    let mut lines = Vec::new();

    fn components(node: &crate::graph::GraphNode) -> Vec<(&'static str, &str)> {
        let mut result = Vec::new();
        if node.is_lore_active() {
            result.push(("Lore", node.lore_note.as_deref().unwrap_or_default()));
        }
        if node.is_gameplay_active() {
            result.push((
                "Gameplay",
                node.gameplay_note.as_deref().unwrap_or_default(),
            ));
        }
        if node.is_reference_active() {
            result.push((
                "Reference",
                node.reference_note.as_deref().unwrap_or_default(),
            ));
        }
        result
    }

    match extension {
        "md" => {
            lines.push("# Проект: ".to_string());
            lines.push(project.project_name.clone());
            lines.push("".to_string());
            lines.push("".to_string());

            for &node_id in &order {
                if let Some(node) = project.node(node_id) {
                    lines.push(format!("## {}", node.title));
                    if !node.content.is_empty() {
                        lines.push(node.content.clone());
                        lines.push("".to_string());
                    }
                    let notes = components(node);
                    if !notes.is_empty() {
                        lines.push("### Components".to_string());
                        for (name, text) in notes {
                            lines.push(format!("#### {name}\n{text}"));
                        }
                        lines.push(String::new());
                    }
                    lines.push("### Выходы:".to_string());
                    for port in &node.outputs {
                        let target_desc = port
                            .target
                            .and_then(|tid| project.node(tid))
                            .map(|n| n.title.clone())
                            .unwrap_or_else(|| "неизвестно".to_string());
                        lines.push(format!("- {}: {}", port.label, target_desc));
                    }
                    lines.push("".to_string());
                }
            }
        }
        "fountain" => {
            for &node_id in &order {
                if let Some(node) = project.node(node_id) {
                    lines.push(format!(
                        ":: {} [{}] ::",
                        node.kind.clone().label(crate::i18n::Lang::En),
                        node.title
                    ));
                    if !node.content.is_empty() {
                        lines.push(format!(":: {} ::", node.content));
                    }
                    for (name, text) in components(node) {
                        lines.push(format!(":: {name} ::\n{text}"));
                    }
                    lines.push("::".to_string());
                    lines.push("".to_string());

                    lines.push(":: scene ::".to_string());
                    for port in &node.outputs {
                        let target_desc = port
                            .target
                            .and_then(|tid| project.node(tid))
                            .map(|n| n.title.clone())
                            .unwrap_or_else(|| "неизвестно".to_string());
                        lines.push(format!(":: {} -> {} ::", port.label, target_desc));
                    }
                    lines.push("::".to_string());
                    lines.push("".to_string());
                }
            }
        }
        "txt" => {
            for &node_id in &order {
                if let Some(node) = project.node(node_id) {
                    lines.push(format!("[{}]", node.title));
                    if !node.content.is_empty() {
                        lines.push(node.content.clone());
                    }
                    for (name, text) in components(node) {
                        lines.push(format!("{name}:\n{text}"));
                    }
                    lines.push("---".to_string());
                    lines.push("Выходы:".to_string());
                    for port in &node.outputs {
                        let target_desc = port
                            .target
                            .and_then(|tid| project.node(tid))
                            .map(|n| n.title.clone())
                            .unwrap_or_else(|| "неизвестно".to_string());
                        lines.push(format!("- {}: {}", port.label, target_desc));
                    }
                    lines.push("".to_string());
                }
            }
        }
        _ => return None,
    }

    Some(lines.join("\n"))
}
