use crate::graph::LoreCraftProject;
use eframe::egui;
use std::collections::HashSet;
/// Левая панель: иерархическое дерево узлов сверху вниз.
/// Возвращает id узла, по которому кликнули (если был клик в этом кадре).
#[allow(dead_code)]
pub fn show(
    ui: &mut egui::Ui,
    project: &LoreCraftProject,
    active_id: Option<u64>,
    lang: crate::i18n::Lang,
) -> Option<u64> {
    let mut clicked: Option<u64> = None;
    egui::ScrollArea::vertical().show(ui, |ui| {
        // Корни: узлы без входящих связей.
        let targeted: HashSet<u64> = project
            .nodes
            .iter()
            .flat_map(|n| n.outputs.iter().filter_map(|p| p.target))
            .collect();
        let roots: Vec<u64> = project
            .nodes
            .iter()
            .filter(|n| !targeted.contains(&n.id))
            .map(|n| n.id)
            .collect();
        let mut visited: HashSet<u64> = HashSet::new();
        if roots.is_empty() {
            // Все узлы в циклах — начинаем со всех подряд, visited не даст зациклиться.
            for n in &project.nodes {
                visit(
                    ui,
                    project,
                    n.id,
                    &mut visited,
                    0,
                    active_id,
                    &mut clicked,
                    lang,
                );
            }
        } else {
            for id in roots {
                visit(
                    ui,
                    project,
                    id,
                    &mut visited,
                    0,
                    active_id,
                    &mut clicked,
                    lang,
                );
            }
            // Узлы, недостижимые из корней (циклы), добавляем в конце.
            for n in &project.nodes {
                if !visited.contains(&n.id) {
                    visit(
                        ui,
                        project,
                        n.id,
                        &mut visited,
                        0,
                        active_id,
                        &mut clicked,
                        lang,
                    );
                }
            }
        }
    });
    clicked
}

#[allow(dead_code)]
fn visit(
    ui: &mut egui::Ui,
    project: &LoreCraftProject,
    id: u64,
    visited: &mut HashSet<u64>,
    depth: usize,
    active_id: Option<u64>,
    clicked: &mut Option<u64>,
    lang: crate::i18n::Lang,
) {
    if !visited.insert(id) {
        return; // уже был — защита от циклов
    }
    let Some(node) = project.node(id) else {
        return;
    };
    ui.horizontal(|ui| {
        ui.add_space(depth as f32 * 14.0);
        let (dot_rect, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
        ui.painter()
            .circle_filled(dot_rect.center(), 4.0, node.kind.clone().color());
        let label = format!("{} ({})", node.title, node.kind.clone().label(lang));
        if ui.selectable_label(active_id == Some(id), label).clicked() {
            *clicked = Some(id);
        }
    });
    for port in &node.outputs {
        if let Some(target) = port.target {
            if visited.contains(&target) {
                ui.horizontal(|ui| {
                    ui.add_space((depth + 1) as f32 * 14.0);
                    ui.label(
                        egui::RichText::new(format!("-> {} (уже выше)", port.label))
                            .small()
                            .color(egui::Color32::GRAY),
                    );
                });
            } else {
                ui.horizontal(|ui| {
                    ui.add_space((depth + 1) as f32 * 14.0);
                    ui.label(egui::RichText::new(format!("-> {}", port.label)).small());
                });
                visit(
                    ui,
                    project,
                    target,
                    visited,
                    depth + 1,
                    active_id,
                    clicked,
                    lang,
                );
            }
        }
    }
}
