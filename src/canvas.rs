use crate::canvas_draw::{draw_curve, draw_grid, input_pos};
use crate::canvas_nav::{center_on, handle_pan, handle_zoom};
use crate::graph::LoreCraftProject;
use crate::node_ui::{show_node_content, PendingWire, NODE_W};
use crate::theme;
use eframe::egui;
use std::collections::HashMap;

#[derive(Default)]
pub struct CanvasState {
    pub pending_wire: Option<PendingWire>,
    /// Координаты выходов прошлого кадра: (узел, порт) -> экранная точка.
    pub port_pos: HashMap<(u64, u64), egui::Pos2>,
    /// Прямоугольники узлов прошлого кадра.
    pub node_rects: HashMap<u64, egui::Rect>,
    /// Измеренные экранные высоты карточек в координатах мира.
    pub node_heights: HashMap<u64, f32>,
    pub pending_add: bool,
    pub pending_center_active: bool,
    pub pending_center_id: Option<u64>,
    /// Изменение содержимого или структуры, требующее перерасчёта раскладки.
    layout_signature: Option<u64>,
    /// Накопленная прокрутка до следующего шага масштаба.
    pub zoom_accum: f32,
}

fn world_to_screen(origin: egui::Pos2, pan: [f32; 2], zoom: f32, pos: [f32; 2]) -> egui::Pos2 {
    egui::pos2(
        origin.x + pan[0] + pos[0] * zoom,
        origin.y + pan[1] + pos[1] * zoom,
    )
}

pub fn show(
    ui: &mut egui::Ui,
    project: &mut LoreCraftProject,
    state: &mut CanvasState,
    active_id: &mut Option<u64>,
    lang: crate::i18n::Lang,
) {
    let rect = ui.max_rect();
    let origin = rect.min;
    let ctx = ui.ctx().clone();
    // Страховка от битого zoom/pan (NaN из файла): деление и Area с NaN ломают layout.
    if !project.zoom.is_finite() || project.zoom <= 0.0 {
        project.zoom = 1.0;
    }
    if !project.pan[0].is_finite() || !project.pan[1].is_finite() {
        project.pan = [0.0, 0.0];
    }

    // --- Отложенные команды с верхней панели / дерева ---
    if state.pending_add {
        state.pending_add = false;
        let local_center = rect.center() - rect.min.to_vec2();
        let wx = (local_center.x - project.pan[0]) / project.zoom - NODE_W * 0.5;
        let wy = (local_center.y - project.pan[1]) / project.zoom - 120.0;
        let title = project.next_node_title(crate::i18n::t(lang, "node.scene"));
        let id = project.add_node(crate::graph::NodeKind::Scene, &title, [wx, wy]);
        crate::layout::auto_layout_with_heights(project, &state.node_heights);
        *active_id = Some(id);
        state.pending_center_id = Some(id);
    }
    if state.pending_center_active {
        state.pending_center_active = false;
        project.zoom = 1.0;
        if let Some(id) = *active_id {
            center_on(project, state, rect, id);
        }
    }
    if let Some(id) = state.pending_center_id.take() {
        center_on(project, state, rect, id);
    }

    handle_zoom(project, state, &ctx, rect);
    handle_pan(project, &ctx, rect, state);

    // Учитываем высоты, измеренные на предыдущем кадре, и применяем раскладку
    // до создания Area, чтобы новые позиции использовались сразу.
    use std::hash::{Hash, Hasher};
    let mut signature = std::collections::hash_map::DefaultHasher::new();
    for node in &project.nodes {
        node.id.hash(&mut signature);
        node.title.hash(&mut signature);
        node.content.hash(&mut signature);
        for output in &node.outputs {
            output.id.hash(&mut signature);
            output.label.hash(&mut signature);
            output.target.hash(&mut signature);
        }
    }
    let signature = signature.finish();
    let layout_changed = state.layout_signature != Some(signature);
    state.layout_signature = Some(signature);
    state
        .node_heights
        .retain(|id, _| project.nodes.iter().any(|node| node.id == *id));
    if layout_changed {
        crate::layout::auto_layout_with_heights(project, &state.node_heights);
    }

    if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
        state.pending_wire = None;
    }

    let background_painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Background,
            egui::Id::new("canvas_background"),
        ))
        .with_clip_rect(rect);
    background_painter.rect_filled(rect, 0.0, theme::CANVAS_BG);
    draw_grid(&background_painter, rect, project.pan, project.zoom);
    // --- Узлы ---
    let mut fresh_ports: HashMap<(u64, u64), egui::Pos2> = HashMap::new();
    let mut fresh_rects: HashMap<u64, egui::Rect> = HashMap::new();
    let zoom = project.zoom;
    for idx in 0..project.nodes.len() {
        let node_id = project.nodes[idx].id;
        let screen_pos = world_to_screen(origin, project.pan, zoom, project.nodes[idx].pos);
        let is_active = *active_id == Some(node_id);
        let area = egui::Area::new(egui::Id::new(("node", node_id)))
            .fixed_pos(screen_pos.round())
            .movable(false)
            .constrain(false)
            .order(egui::Order::Middle)
            .show(ui.ctx(), |ui| {
                ui.set_clip_rect(rect);
                let spine_ports: std::collections::HashSet<u64> = project.nodes[idx].outputs.iter().filter_map(|port| {
                    port.target.and_then(|id| project.node(id)).filter(|target| matches!(target.kind, crate::graph::NodeKind::Scene | crate::graph::NodeKind::End)).map(|_| port.id)
                }).collect();
                let node = &mut project.nodes[idx];
                show_node_content(
                    ui,
                    node,
                    zoom,
                    is_active,
                    active_id,
                    &mut state.pending_wire,
                    &mut fresh_ports,
                    &spine_ports,
                    lang,
                );
            });
        fresh_rects.insert(node_id, area.response.rect);
        if area.response.clicked() {
            *active_id = Some(node_id);
        }
    }

    let auto_parent = project
        .nodes
        .iter()
        .find(|node| {
            node.kind == crate::graph::NodeKind::Scene
                && node.content.trim().chars().count() >= 15
                && node.content.split_whitespace().count() >= 2
                && !node
                    .outputs
                    .iter()
                    .filter_map(|port| port.target)
                    .filter_map(|id| project.node(id))
                    .any(|child| {
                        matches!(
                            child.kind,
                            crate::graph::NodeKind::Scene | crate::graph::NodeKind::End
                        )
                    })
        })
        .map(|node| node.id);
    if let Some(parent) = auto_parent {
        let branch_word = crate::i18n::t(lang, "node.branch");
        let scene_word = crate::i18n::t(lang, "node.scene");
        if project
            .add_typed_branch(
                parent,
                crate::graph::NodeKind::Scene,
                300.0,
                branch_word,
                scene_word,
            )
            .is_some()
        {
            crate::layout::auto_layout_with_heights(project, &state.node_heights);
        }
    }

    state.port_pos = fresh_ports;
    state.node_rects = fresh_rects;
    // Провода находятся в фоне: поверх сетки, под карточками узлов.
    for node in &project.nodes {
        for output in &node.outputs {
            let (Some(from), Some(target_id)) =
                (state.port_pos.get(&(node.id, output.id)), output.target)
            else {
                continue;
            };
            if let Some(target_rect) = state.node_rects.get(&target_id) {
                draw_curve(
                    &background_painter,
                    *from,
                    input_pos(target_rect),
                    node.kind.clone().color(),
                    2.0 * zoom,
                );
            }
        }
    }
    let mut height_changed = false;
    for node in &project.nodes {
        if let Some(rect) = state.node_rects.get(&node.id) {
            let height = rect.height() / zoom;
            if state.node_heights.get(&node.id).is_some_and(|previous| (height - previous).abs() > 1.0) {
                height_changed = true;
            }
            state.node_heights.insert(node.id, height);
        }
    }
    if height_changed {
        crate::layout::auto_layout_with_heights(project, &state.node_heights);
    }

    // --- Завершение перетаскивания провода ---
    let released = ctx.input(|i| i.pointer.primary_released());
    if released {
        if let Some((src_id, port_id)) = state.pending_wire.take() {
            if let Some(pointer) = ctx.input(|i| i.pointer.latest_pos()) {
                let mut found: Option<u64> = None;
                for (tid, trect) in &state.node_rects {
                    if *tid != src_id && input_pos(trect).distance(pointer) < 22.0 {
                        found = Some(*tid);
                        break;
                    }
                }
                if let Some(tid) = found {
                    project.connect(src_id, port_id, tid);
                    crate::layout::auto_layout_with_heights(project, &state.node_heights);
                }
            }
        }
    }

    // --- Маркеры входов и превью провода (поверх всего) ---
    let ports_painter = ctx
        .layer_painter(egui::LayerId::new(
            egui::Order::Middle,
            egui::Id::new("canvas_ports"),
        ))
        .with_clip_rect(rect);
    for n in &project.nodes {
        if let Some(r) = state.node_rects.get(&n.id) {
            let c = input_pos(r);
            ports_painter.circle_filled(c, 6.0 * zoom, egui::Color32::from_rgb(20, 22, 27));
            ports_painter.circle_stroke(
                c,
                6.0 * zoom,
                egui::Stroke::new(2.0 * zoom, n.kind.clone().color()),
            );
        }
    }
    if let Some((src_id, port_id)) = state.pending_wire {
        if let (Some(from), Some(pointer)) = (
            state.port_pos.get(&(src_id, port_id)).copied(),
            ctx.input(|i| i.pointer.latest_pos()),
        ) {
            draw_curve(
                &ports_painter,
                from,
                pointer,
                egui::Color32::WHITE,
                2.0 * zoom,
            );
        }
    }
}
