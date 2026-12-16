use crate::canvas_draw::{draw_curve, draw_grid, input_pos};
use crate::canvas_nav::center_on;
use crate::graph::LoreCraftProject;
use crate::node_ui::{show_node_content, RENDER_SCALE};
use crate::theme;
use eframe::egui;
use std::collections::HashMap;

pub struct CanvasState {
    pub scene_rect: egui::Rect,
    pub port_pos: HashMap<(u64, u64), egui::Pos2>,
    pub node_rects: HashMap<u64, egui::Rect>,
    pub node_heights: HashMap<u64, f32>,
    pub pending_add: bool,
    pub pending_center_active: bool,
    pub pending_center_id: Option<u64>,
    layout_signature: Option<u64>,
    pub last_zoom: f32,
    pub editing_node: Option<u64>,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            scene_rect: egui::Rect::from_min_size(
                egui::pos2(-120.0, -60.0),
                egui::vec2(1200.0, 800.0),
            ),
            port_pos: HashMap::new(),
            node_rects: HashMap::new(),
            node_heights: HashMap::new(),
            pending_add: false,
            pending_center_active: false,
            pending_center_id: None,
            layout_signature: None,
            last_zoom: 1.0,
            editing_node: None,
        }
    }
}

impl CanvasState {
    pub fn reset_layout_cache(&mut self) {
        self.layout_signature = None;
        self.node_rects.clear();
        self.port_pos.clear();
        self.node_heights.clear();
    }
}

pub fn show(
    ui: &mut egui::Ui,
    project: &mut LoreCraftProject,
    state: &mut CanvasState,
    active_id: &mut Option<u64>,
    lang: crate::i18n::Lang,
    reading_mode: bool,
) {
    let rect = ui.max_rect();
    let ctx = ui.ctx().clone();
    if !project.zoom.is_finite() || project.zoom <= 0.0 {
        project.zoom = 1.0;
    }
    if !state.scene_rect.is_positive() || !state.scene_rect.is_finite() {
        state.scene_rect =
            egui::Rect::from_min_size(egui::pos2(-120.0, -60.0), egui::vec2(1200.0, 800.0));
    }

    if state.pending_add {
        state.pending_add = false;
        let pos = state.scene_rect.center() - egui::vec2(120.0, 120.0);
        let title = project.next_node_title(crate::i18n::t(lang, "node.scene"));
        let id = project.add_node(crate::graph::NodeKind::Scene, &title, [pos.x, pos.y]);
        *active_id = Some(id);
        state.pending_center_id = Some(id);
    }
    if state.pending_center_active {
        state.pending_center_active = false;
        if let Some(id) = *active_id {
            center_on(project, state, rect, id);
        }
    }
    if let Some(id) = state.pending_center_id.take() {
        center_on(project, state, rect, id);
    }

    use std::hash::{Hash, Hasher};
    let mut signature = std::collections::hash_map::DefaultHasher::new();
    for node in &project.nodes {
        node.id.hash(&mut signature);
        node.title.hash(&mut signature);
        node.content.hash(&mut signature);
        node.width.to_bits().hash(&mut signature);
        for output in &node.outputs {
            output.id.hash(&mut signature);
            output.label.hash(&mut signature);
            output.target.hash(&mut signature);
        }
    }
    reading_mode.hash(&mut signature);
    let signature = signature.finish();
    let hidden = if reading_mode {
        project.hidden_in_reading_mode()
    } else {
        Default::default()
    };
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
        if project
            .add_typed_branch(
                parent,
                crate::graph::NodeKind::Scene,
                300.0,
                crate::i18n::t(lang, "node.branch"),
                crate::i18n::t(lang, "node.scene"),
            )
            .is_some()
        {
            crate::layout::auto_layout_filtered(project, &state.node_heights, &hidden);
            state.layout_signature = None;
        }
    }
    if state.layout_signature != Some(signature) {
        crate::layout::auto_layout_filtered(project, &state.node_heights, &hidden);
        state.layout_signature = Some(signature);
    }
    state
        .node_heights
        .retain(|id, _| project.nodes.iter().any(|node| node.id == *id));

    ui.painter().rect_filled(rect, 0.0, theme::CANVAS_BG);
    project.zoom = (rect.width() / state.scene_rect.width().max(1.0) * RENDER_SCALE)
        .clamp(0.25, 2.0);
    let view_origin = rect.center().to_vec2()
        - state.scene_rect.center().to_vec2() * (project.zoom / RENDER_SCALE);
    let grid_painter = ui.painter().with_clip_rect(rect);
    draw_grid(&grid_painter, rect, project.zoom, view_origin);
    let mut double_clicked = None;
    let scene_response = egui::Scene::new()
        .zoom_range(0.125..=1.0)
        .max_inner_size(egui::vec2(1_000_000.0, 1_000_000.0))
        .show(ui, &mut state.scene_rect, |ui| {
            let mut ports = HashMap::new();
            let mut rects = HashMap::new();
            let scene_rect = ui.max_rect();

            for idx in 0..project.nodes.len() {
                let node_id = project.nodes[idx].id;
                if hidden.contains(&node_id) {
                    continue;
                }
                let is_active = *active_id == Some(node_id);
                let spine_ports: std::collections::HashSet<u64> = project.nodes[idx]
                    .outputs
                    .iter()
                    .filter_map(|port| {
                        port.target
                            .and_then(|id| project.node(id))
                            .filter(|target| {
                                matches!(
                                    target.kind,
                                    crate::graph::NodeKind::Scene | crate::graph::NodeKind::End
                                )
                            })
                            .map(|_| port.id)
                    })
                    .collect();
                let node = &mut project.nodes[idx];
                let width = node.width.clamp(160.0, 720.0);
                let node_rect = egui::Rect::from_min_size(
                    egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE),
                    egui::vec2(width * RENDER_SCALE, 4000.0),
                );
                let response =
                    ui.allocate_new_ui(egui::UiBuilder::new().max_rect(node_rect), |ui| {
                        show_node_content(
                            ui,
                            node,
                            is_active,
                            active_id,
                            &mut ports,
                            &spine_ports,
                            lang,
                        );
                    });
                rects.insert(node_id, response.response.rect);
                if response.response.clicked() {
                    *active_id = Some(node_id);
                }
                if response.response.double_clicked() {
                    *active_id = Some(node_id);
                    double_clicked = Some(node_id);
                }
            }

            let painter = ui.painter().with_clip_rect(scene_rect);
            for node in &project.nodes {
                for output in &node.outputs {
                    let (Some(from), Some(target_id)) =
                        (ports.get(&(node.id, output.id)), output.target)
                    else {
                        continue;
                    };
                    if hidden.contains(&target_id) {
                        continue;
                    }
                    if let Some(target_rect) = rects.get(&target_id) {
                        draw_curve(
                            &painter,
                            *from,
                            input_pos(target_rect),
                            node.kind.color(),
                            2.0 * RENDER_SCALE,
                        );
                    }
                }
            }
            for node in &project.nodes {
                if let Some(node_rect) = rects.get(&node.id) {
                    let center = input_pos(node_rect);
                    painter.circle_filled(
                        center,
                        6.0 * RENDER_SCALE,
                        egui::Color32::from_rgb(20, 22, 27),
                    );
                    painter.circle_stroke(
                        center,
                        6.0 * RENDER_SCALE,
                        egui::Stroke::new(2.0_f32 * RENDER_SCALE, node.kind.color()),
                    );
                }
            }
            (ports, rects)
        });
    if let Some(id) = double_clicked {
        state.editing_node = Some(id);
    }
    state.port_pos = scene_response.inner.0;
    state.node_rects = scene_response.inner.1;
    let zoom = rect.width() / state.scene_rect.width().max(1.0) * RENDER_SCALE;
    project.zoom = zoom;
    state.last_zoom = zoom;

    if let Some(id) = state.editing_node {
        let mut open = true;
        let mut done = false;
        if let Some(node) = project.node_mut(id) {
            egui::Window::new(crate::i18n::t(lang, "props.name"))
                .id(egui::Id::new(("edit_node", id)))
                .order(egui::Order::Foreground)
                .collapsible(false)
                .open(&mut open)
                .show(&ctx, |ui| {
                    ui.text_edit_singleline(&mut node.title);
                    ui.add(egui::TextEdit::multiline(&mut node.content).desired_rows(8));
                    if ui.button("Готово").clicked() {
                        done = true;
                    }
                });
        } else {
            open = false;
        }
        if done {
            open = false;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            open = false;
        }
        if ctx.input(|i| {
            i.pointer.any_click()
                && !ctx
                    .layer_id_at(i.pointer.interact_pos().unwrap_or(rect.center()))
                    .is_some_and(|layer| layer.order == egui::Order::Foreground)
        }) {
            open = false;
        }
        if !open {
            state.editing_node = None;
        }
    }

    let mut height_changed = false;
    for node in &project.nodes {
        if let Some(node_rect) = state.node_rects.get(&node.id) {
            let height = node_rect.height() / RENDER_SCALE;
            if state
                .node_heights
                .get(&node.id)
                .is_none_or(|previous| (height - previous).abs() > 2.0)
            {
                state.node_heights.insert(node.id, height);
                height_changed = true;
            }
        }
    }
    if height_changed {
        crate::layout::auto_layout_filtered(project, &state.node_heights, &hidden);
        ctx.request_repaint();
    }
}
