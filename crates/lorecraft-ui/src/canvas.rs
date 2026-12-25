use crate::canvas_draw::{attached_input_pos, draw_attached_bus_curve, draw_attached_edge, draw_edge, draw_grid, input_pos, EdgeStyle};
use crate::canvas_nav::{center_on, center_on_with_margin_target, CameraTransition};
use crate::graph::{LoreCraftProject, NodeKind};
use crate::node_ui::{show_node_content, show_wing, RENDER_SCALE, WING_GAP, WING_W};
use crate::theme;
use eframe::egui;
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CanvasAction {
    CreateBranch(u64),
    Rename(u64),
    Delete(u64),
    EditDrawing(u64),
    DrawingStrokeFinished,
}

pub struct CanvasState {
    pub scene_rect: egui::Rect,
    pub port_pos: HashMap<(u64, u64), egui::Pos2>,
    pub node_rects: HashMap<u64, egui::Rect>,
    pub node_heights: HashMap<u64, f32>,
    story_content: HashMap<u64, (String, Vec<crate::characters::StateChange>)>,
    pub pending_add: bool,
    pub pending_center_active: bool,
    pub pending_center_id: Option<u64>,
    pub pending_smooth_center_id: Option<u64>,
    pub pending_center_top_id: Option<u64>,
    pub pending_center_margin_id: Option<u64>,
    camera_transition: Option<CameraTransition>,
    layout_signature: Option<u64>,
    pub last_zoom: f32,
    pub last_canvas_size: egui::Vec2,
}

impl Default for CanvasState {
    fn default() -> Self {
        Self {
            scene_rect: egui::Rect::from_min_size(egui::pos2(-120.0, -60.0), egui::vec2(1200.0, 800.0)),
            port_pos: HashMap::new(),
            node_rects: HashMap::new(),
            node_heights: HashMap::new(),
            story_content: HashMap::new(),
            pending_add: false,
            pending_center_active: false,
            pending_center_id: None,
            pending_center_top_id: None,
            pending_smooth_center_id: None,
            pending_center_margin_id: None,
            camera_transition: None,
            layout_signature: None,
            last_zoom: 1.0,
            last_canvas_size: egui::Vec2::ZERO,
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

    pub fn invalidate_layout(&mut self) {
        self.layout_signature = None;
    }

    pub fn pan_center_to(&mut self, center: egui::Pos2) {
        self.scene_rect = egui::Rect::from_center_size(center, self.scene_rect.size());
        self.camera_transition = None;
        self.pending_center_active = false;
        self.pending_center_id = None;
        self.pending_center_top_id = None;
        self.pending_smooth_center_id = None;
        self.pending_center_margin_id = None;
    }

    /// Records the loaded project's story fields so the first frame after opening
    /// does not treat existing content as a new edit and auto-create a branch.
    pub fn prime_story_content(&mut self, project: &LoreCraftProject) {
        self.story_content = project.nodes.iter().map(|node| (node.id, (node.content.clone(), node.state_changes.clone()))).collect();
    }

    /// Effective layout height per node: the measured full painted extent
    /// (card plus visible stacked wings) recorded by the last canvas paint.
    /// Nodes that have not been painted yet fall back to an estimate.
    pub fn layout_heights(&self, project: &LoreCraftProject, reading_mode: bool) -> HashMap<u64, f32> {
        let mut heights = HashMap::with_capacity(project.nodes.len());
        for node in &project.nodes {
            let height = self.node_heights.get(&node.id).copied().unwrap_or_else(|| estimated_node_height(node, reading_mode));
            heights.insert(node.id, height);
        }
        heights
    }
}

fn estimated_node_height(node: &crate::graph::GraphNode, reading_mode: bool) -> f32 {
    let mut left = 0.0;
    if node.is_lore_active() {
        left = crate::node_ui::wing_height(node.lore_note.as_deref().unwrap_or_default());
    }
    if !reading_mode && node.is_reference_active() {
        if left > 0.0 {
            left += 3.0;
        }
        left += crate::node_ui::wing_height(node.reference_note.as_deref().unwrap_or_default());
    }
    let right =
        if !reading_mode && node.is_gameplay_active() { crate::node_ui::wing_height(node.gameplay_note.as_deref().unwrap_or_default()) } else { 0.0 };
    crate::layout::DEFAULT_CARD_H.max(left).max(right)
}

#[derive(Clone, Copy)]
struct CanvasTransform {
    screen_center: egui::Pos2,
    scene_center: egui::Pos2,
    scale: f32,
}

impl CanvasTransform {
    fn new(rect: egui::Rect, scene_rect: egui::Rect) -> Self {
        let scale = (rect.width() / scene_rect.width().max(1.0)).min(rect.height() / scene_rect.height().max(1.0)).clamp(0.125, 1.0);
        Self { screen_center: rect.center(), scene_center: scene_rect.center(), scale }
    }

    fn world_to_screen(&self, world: [f32; 2]) -> egui::Pos2 {
        egui::pos2(
            self.screen_center.x + (world[0] - self.scene_center.x) * self.scale,
            self.screen_center.y + (world[1] - self.scene_center.y) * self.scale,
        )
    }

    fn screen_to_world(&self, screen: egui::Pos2) -> [f32; 2] {
        [self.scene_center.x + (screen.x - self.screen_center.x) / self.scale, self.scene_center.y + (screen.y - self.screen_center.y) / self.scale]
    }
}

/// Screen-space bounds of drawing strokes using the exact same anchor scaling
/// and `world_to_screen` transform as `paint_drawing_strokes`.
fn drawing_screen_bounds(
    anchor_pos: [f32; 2],
    strokes: &[crate::graph::DrawingStroke],
    world_to_screen: impl Fn([f32; 2]) -> egui::Pos2,
) -> Option<egui::Rect> {
    let bounds = crate::node_ui::drawing_stroke_bounds(anchor_pos, strokes, 8.0)?;
    let min = world_to_screen([bounds.min.x * RENDER_SCALE, bounds.min.y * RENDER_SCALE]);
    let max = world_to_screen([bounds.max.x * RENDER_SCALE, bounds.max.y * RENDER_SCALE]);
    Some(egui::Rect::from_min_max(min, max))
}

#[allow(clippy::too_many_arguments)]
pub fn show(
    ui: &mut egui::Ui,
    project: &mut LoreCraftProject,
    state: &mut CanvasState,
    active_id: &mut Option<u64>,
    editing_drawing_id: &mut Option<u64>,
    lang: crate::i18n::Lang,
    edge_style: EdgeStyle,
    reading_mode: bool,
    show_structure: bool,
    project_path: Option<&std::path::Path>,
    playing_audio_id: Option<u64>,
) -> Option<CanvasAction> {
    let rect = ui.max_rect();
    let ctx = ui.ctx().clone();
    if state.last_canvas_size.x > 0.0
        && state.last_canvas_size.y > 0.0
        && rect.width() > 10.0
        && rect.height() > 10.0
        && (rect.size() - state.last_canvas_size).length_sq() > 0.5
    {
        let scene_scale = state.last_canvas_size.x / state.scene_rect.width().max(1.0);
        state.scene_rect = egui::Rect::from_center_size(state.scene_rect.center(), rect.size() / scene_scale);
    }
    if rect.width() > 10.0 && rect.height() > 10.0 {
        state.last_canvas_size = rect.size();
    }
    if !project.zoom.is_finite() || project.zoom <= 0.0 {
        project.zoom = 1.0;
    }
    if !state.scene_rect.is_positive() || !state.scene_rect.is_finite() {
        state.scene_rect = egui::Rect::from_min_size(egui::pos2(-120.0, -60.0), egui::vec2(1200.0, 800.0));
    }

    if state.pending_add {
        state.pending_add = false;
        let pos = state.scene_rect.center() - egui::vec2(120.0, 120.0);
        let title = project.next_node_title(crate::i18n::t(lang, "node.scene"));
        let id = project.add_node(crate::graph::NodeKind::Scene, &title, [pos.x, pos.y]);
        *active_id = Some(id);
        state.pending_center_top_id = Some(id);
    }
    if state.pending_center_active {
        state.pending_center_active = false;
        state.camera_transition = None;
        if let Some(id) = *active_id {
            center_on(project, state, rect, id);
        }
    }
    if let Some(id) = state.pending_center_margin_id.take() {
        let now = ctx.input(|input| input.time);
        if let Some((to_center, to_size)) = center_on_with_margin_target(project, state, rect, id) {
            state.camera_transition = Some(CameraTransition::new(state.scene_rect, to_center, to_size, now));
            ctx.request_repaint();
        }
    }
    if let Some(id) = state.pending_center_id.take() {
        state.camera_transition = None;
        center_on(project, state, rect, id);
    }
    if let Some(id) = state.pending_smooth_center_id.take() {
        if let Some(target_center) = crate::canvas_nav::pan_target(project, state, id) {
            let now = ctx.input(|input| input.time);
            let size = state.scene_rect.size();
            state.camera_transition = Some(CameraTransition::new(state.scene_rect, target_center, size, now));
            ctx.request_repaint();
        }
    }
    if let Some(transition) = state.camera_transition {
        let now = ctx.input(|input| input.time);
        let (center, size) = transition.sample(now);
        state.scene_rect = egui::Rect::from_center_size(center, size);
        let zoom = rect.width() / state.scene_rect.width().max(1.0) * RENDER_SCALE;
        project.zoom = zoom.clamp(0.25, 2.0);
        if transition.is_finished(now) {
            state.camera_transition = None;
        } else {
            state.camera_transition = Some(transition);
            ctx.request_repaint();
        }
    }

    use std::hash::{Hash, Hasher};
    let mut signature = std::collections::hash_map::DefaultHasher::new();
    for node in &project.nodes {
        node.id.hash(&mut signature);
        std::mem::discriminant(&node.kind).hash(&mut signature);
        std::mem::discriminant(&node.option_mode).hash(&mut signature);
        node.has_left_wing(reading_mode).hash(&mut signature);
        node.has_right_wing(reading_mode).hash(&mut signature);
        node.width.to_bits().hash(&mut signature);
        for output in &node.outputs {
            output.target.hash(&mut signature);
        }
    }
    reading_mode.hash(&mut signature);
    let signature = signature.finish();
    let hidden = if reading_mode { project.hidden_in_reading_mode() } else { Default::default() };
    if reading_mode || editing_drawing_id.as_ref().is_none_or(|id| project.node(*id).is_none_or(|node| node.kind != NodeKind::Drawing)) {
        *editing_drawing_id = None;
    }
    let changed_story: std::collections::HashSet<u64> = project
        .nodes
        .iter()
        .filter(|node| state.story_content.get(&node.id).is_some_and(|(content, changes)| content != &node.content || changes != &node.state_changes))
        .map(|node| node.id)
        .collect();
    for node in &project.nodes {
        if changed_story.contains(&node.id) || !state.story_content.contains_key(&node.id) {
            state.story_content.insert(node.id, (node.content.clone(), node.state_changes.clone()));
        }
    }
    let auto_parent = project
        .nodes
        .iter()
        .find(|node| {
            changed_story.contains(&node.id)
                && matches!(node.kind, crate::graph::NodeKind::Scene | crate::graph::NodeKind::State)
                && ((node.content.trim().chars().count() >= 15 && node.content.split_whitespace().count() >= 2)
                    || (node.kind == crate::graph::NodeKind::State && !node.state_changes.is_empty()))
                && !node.outputs.iter().filter_map(|port| port.target).filter_map(|id| project.node(id)).any(|child| child.kind.is_spine())
        })
        .map(|node| node.id);
    if let Some(parent) = auto_parent {
        if project
            .add_typed_branch(parent, crate::graph::NodeKind::Scene, 300.0, crate::i18n::t(lang, "node.branch"), crate::i18n::t(lang, "node.scene"))
            .is_some()
        {
            let heights = state.layout_heights(project, reading_mode);
            crate::layout::auto_layout_filtered(project, &heights, &hidden, reading_mode, crate::node_ui::layout_metrics());
            state.layout_signature = None;
        }
    }
    if state.layout_signature != Some(signature) {
        let heights = state.layout_heights(project, reading_mode);
        crate::layout::auto_layout_filtered(project, &heights, &hidden, reading_mode, crate::node_ui::layout_metrics());
        state.layout_signature = Some(signature);
    }
    if let Some(id) = state.pending_center_top_id.take() {
        if let Some(node) = project.node(id) {
            let width = node.width.clamp(160.0, 720.0).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 });
            let height = state.node_heights.get(&id).copied().unwrap_or(crate::layout::DEFAULT_CARD_H);
            let target_center = egui::pos2((node.pos[0] + width * 0.5) * RENDER_SCALE, (node.pos[1] + height * 0.35) * RENDER_SCALE);
            let now = ctx.input(|input| input.time);
            let size = state.scene_rect.size();
            state.camera_transition = Some(CameraTransition::new(state.scene_rect, target_center, size, now));
            ctx.request_repaint();
        }
    }
    let node_ids: std::collections::HashSet<_> = project.nodes.iter().map(|node| node.id).collect();
    state.node_heights.retain(|id, _| node_ids.contains(id));

    ui.painter().rect_filled(rect, 0.0, theme::palette(ui.ctx()).canvas);
    project.zoom = (rect.width() / state.scene_rect.width().max(1.0) * RENDER_SCALE).clamp(0.25, 2.0);
    let view_origin = rect.center().to_vec2() - state.scene_rect.center().to_vec2() * (project.zoom / RENDER_SCALE);
    let grid_painter = ui.painter().with_clip_rect(rect);
    draw_grid(&grid_painter, rect, project.zoom, view_origin);
    let structure_heights = if show_structure { state.layout_heights(project, reading_mode) } else { HashMap::new() };
    let mut double_clicked = None;
    let mut context_action = None;
    let drawing_edit_active =
        !reading_mode && editing_drawing_id.as_ref().is_some_and(|id| project.node(*id).is_some_and(|node| node.kind == NodeKind::Drawing));
    let drawing_scroll = if drawing_edit_active && ctx.input(|input| input.pointer.latest_pos().is_some_and(|pos| rect.contains(pos))) {
        ctx.input_mut(|input| {
            let delta = input.smooth_scroll_delta;
            input.smooth_scroll_delta = egui::Vec2::ZERO;
            delta
        })
    } else {
        egui::Vec2::ZERO
    };
    let scene_response =
        egui::Scene::new().zoom_range(0.125..=1.0).max_inner_size(egui::vec2(1_000_000.0, 1_000_000.0)).show(ui, &mut state.scene_rect, |ui| {
            let mut ports = HashMap::new();
            let mut rects = HashMap::new();
            let mut card_heights = HashMap::new();
            let mut measured_layout_heights = HashMap::new();
            let scene_rect = ui.max_rect();
            let characters = &project.characters;
            let node_index: std::collections::HashMap<u64, usize> = project.nodes.iter().enumerate().map(|(idx, node)| (node.id, idx)).collect();
            let primary_option_ids: std::collections::HashSet<u64> =
                project.nodes.iter().filter(|parent| parent.kind == NodeKind::Choice).filter_map(|parent| parent.primary_option_id).collect();

            if show_structure {
                let structure_painter = ui.painter().with_clip_rect(scene_rect);
                draw_structure_clusters(&structure_painter, project, &structure_heights, &hidden, lang);
            }

            for idx in 0..project.nodes.len() {
                let node_id = project.nodes[idx].id;
                if hidden.contains(&node_id) {
                    continue;
                }
                let is_active = *active_id == Some(node_id);
                let is_primary_option = primary_option_ids.contains(&node_id);
                let can_delete = project.can_delete_node(node_id);
                let source = &project.nodes[idx];
                let jump_title = if source.kind == crate::graph::NodeKind::Jump {
                    source.redirect_target.and_then(|id| node_index.get(&id)).map(|&i| project.nodes[i].title.clone())
                } else {
                    None
                };
                let children: Vec<_> = source.outputs.iter().filter_map(|port| port.target).filter(|id| !hidden.contains(id)).collect();
                let spine = project.spine_child(source, &children);
                let spine_ports: std::collections::HashSet<u64> =
                    source.outputs.iter().find(|port| port.target.is_some() && port.target == spine).map(|port| port.id).into_iter().collect();
                let attached_ports: HashSet<u64> = source
                    .outputs
                    .iter()
                    .filter(|port| port.target.and_then(|id| node_index.get(&id)).is_some_and(|&i| project.nodes[i].kind.is_attached()))
                    .map(|port| port.id)
                    .collect();
                let node = &mut project.nodes[idx];
                let mut measured = egui::Rect::NOTHING;
                let width = node.width.clamp(160.0, 720.0).max(if node.kind == crate::graph::NodeKind::Chapter { 320.0 } else { 0.0 });
                let node_rect = egui::Rect::from_min_size(
                    egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE),
                    egui::vec2(width * RENDER_SCALE, 1_000_000.0),
                );
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(node_rect), |ui| {
                    show_node_content(
                        ui,
                        node,
                        crate::node_ui::NodeContentContext {
                            characters,
                            is_active,
                            is_primary_option,
                            spine_ports: &spine_ports,
                            attached_ports: &attached_ports,
                            lang,
                            jump_title: jump_title.as_deref(),
                            project_path,
                            playing_audio_id,
                        },
                        active_id,
                        &mut ports,
                    );
                    measured = ui.min_rect();
                });
                let card_rect = egui::Rect::from_min_size(node_rect.min, egui::vec2(width * RENDER_SCALE, measured.height()));
                card_heights.insert(node_id, measured.height() / RENDER_SCALE);
                rects.insert(node_id, card_rect);
                let click = ui.interact(card_rect, egui::Id::new(("node_click", "main", node_id)), egui::Sense::click());
                if click.clicked() {
                    *active_id = Some(node_id);
                }
                if click.double_clicked() {
                    *active_id = Some(node_id);
                    double_clicked = Some(node_id);
                }
                click.context_menu(|ui| {
                    if ui.button(crate::i18n::t(lang, "tree.branch")).clicked() {
                        context_action = Some(CanvasAction::CreateBranch(node_id));
                        ui.close_menu();
                    }
                    if ui.button(crate::i18n::t(lang, "tree.rename")).clicked() {
                        context_action = Some(CanvasAction::Rename(node_id));
                        ui.close_menu();
                    }
                    if can_delete && ui.button(crate::i18n::t(lang, "tree.delete")).clicked() {
                        context_action = Some(CanvasAction::Delete(node_id));
                        ui.close_menu();
                    }
                });
                let mut max_height = measured.height();
                let left_x = (node.pos[0] - WING_GAP - WING_W) * RENDER_SCALE;
                let right_x = (node.pos[0] + width + WING_GAP) * RENDER_SCALE;
                let top_y = node.pos[1] * RENDER_SCALE;
                let mut left_y = top_y;
                let wing_width = WING_W * RENDER_SCALE;
                let wing_height = |s: &str| crate::node_ui::wing_height(s) * RENDER_SCALE;
                if node.is_lore_active() {
                    let note = node.lore_note.as_deref().unwrap_or_default();
                    let h = wing_height(note);
                    let r = show_wing(
                        ui,
                        crate::node_ui::WingContent {
                            rect: egui::Rect::from_min_size(egui::pos2(left_x, left_y), egui::vec2(wing_width, h)),
                            title: crate::i18n::t(lang, "comp.lore"),
                            text: note,
                            color: crate::theme::palette(ui.ctx()).node_color(crate::graph::NodeKind::Lore),
                        },
                        active_id,
                        node_id,
                        "lore",
                        &mut double_clicked,
                    );
                    max_height = max_height.max(r.max.y - top_y);
                    left_y = r.max.y + 6.0 * RENDER_SCALE;
                }
                if !reading_mode {
                    if node.is_reference_active() {
                        let note = node.reference_note.as_deref().unwrap_or_default();
                        let h = wing_height(note);
                        let r = show_wing(
                            ui,
                            crate::node_ui::WingContent {
                                rect: egui::Rect::from_min_size(egui::pos2(left_x, left_y), egui::vec2(wing_width, h)),
                                title: crate::i18n::t(lang, "comp.reference"),
                                text: note,
                                color: if theme::palette(ui.ctx()).paper {
                                    theme::palette(ui.ctx()).node_color(crate::graph::NodeKind::Jump)
                                } else {
                                    egui::Color32::from_rgb(138, 148, 168)
                                },
                            },
                            active_id,
                            node_id,
                            "ref",
                            &mut double_clicked,
                        );
                        let pin = crate::node_ui::reference_pin_position(r);
                        let end = egui::pos2(card_rect.left(), pin.y + 2.0 * RENDER_SCALE);
                        let control1 = egui::pos2(pin.x + 12.0 * RENDER_SCALE, pin.y + 6.0 * RENDER_SCALE);
                        let control2 = egui::pos2(end.x - 12.0 * RENDER_SCALE, end.y + 4.0 * RENDER_SCALE);
                        ui.painter().add(egui::Shape::CubicBezier(egui::epaint::CubicBezierShape::from_points_stroke(
                            [pin, control1, control2, end],
                            false,
                            egui::Color32::TRANSPARENT,
                            egui::Stroke::new(1.5 * RENDER_SCALE, egui::Color32::from_rgb(205, 58, 58)),
                        )));
                        ui.painter().circle_filled(end, 4.0 * RENDER_SCALE, theme::palette(ui.ctx()).card);
                        ui.painter().circle_stroke(end, 4.0 * RENDER_SCALE, egui::Stroke::new(RENDER_SCALE, egui::Color32::from_rgb(205, 58, 58)));
                        max_height = max_height.max(r.max.y - top_y);
                    }
                    if node.is_gameplay_active() {
                        let note = node.gameplay_note.as_deref().unwrap_or_default();
                        let h = wing_height(note);
                        let r = show_wing(
                            ui,
                            crate::node_ui::WingContent {
                                rect: egui::Rect::from_min_size(egui::pos2(right_x, top_y), egui::vec2(wing_width, h)),
                                title: crate::i18n::t(lang, "comp.gameplay"),
                                text: note,
                                color: crate::theme::palette(ui.ctx()).node_color(crate::graph::NodeKind::Quest),
                            },
                            active_id,
                            node_id,
                            "gameplay",
                            &mut double_clicked,
                        );
                        max_height = max_height.max(r.max.y - top_y);
                    }
                }
                let mut layout_rect = card_rect;
                layout_rect.set_height(max_height);
                rects.insert(node_id, layout_rect);
                measured_layout_heights.insert(node_id, max_height / RENDER_SCALE);
            }

            let painter = ui.painter().with_clip_rect(scene_rect);
            let palette = theme::palette(ui.ctx());
            let mut attached_seen: HashMap<u64, usize> = HashMap::new();
            for node in &project.nodes {
                for output in &node.outputs {
                    let (Some(from), Some(target_id)) = (ports.get(&(node.id, output.id)), output.target) else {
                        continue;
                    };
                    if hidden.contains(&target_id) {
                        continue;
                    }
                    let Some(target) = project.node(target_id) else {
                        continue;
                    };
                    let Some(target_rect) = rects.get(&target_id) else {
                        continue;
                    };
                    let color = palette.node_color(node.kind);
                    let thickness = 2.0 * RENDER_SCALE;
                    if target.kind.is_attached() {
                        let seen = attached_seen.entry(node.id).or_insert(0);
                        let elevated = *seen > 0;
                        *seen += 1;
                        let card_height = card_heights.get(&target_id).copied().unwrap_or(target_rect.height() / RENDER_SCALE) * RENDER_SCALE;
                        let card_rect = egui::Rect::from_min_size(target_rect.min, egui::vec2(target_rect.width(), card_height));
                        let to = attached_input_pos(&card_rect, elevated);
                        if elevated {
                            let min_top = rects
                                .values()
                                .filter(|rect| rect.max.x > from.x && rect.min.x < to.x)
                                .map(|rect| rect.min.y)
                                .fold(f32::INFINITY, f32::min);
                            let clearance = if min_top.is_finite() { (from.y - min_top).max(0.0) } else { 0.0 };
                            let lift = (clearance + 34.0 * RENDER_SCALE) * 1.35;
                            draw_attached_bus_curve(&painter, *from, to, lift, color, thickness, edge_style);
                        } else {
                            draw_attached_edge(&painter, *from, to, color, thickness, edge_style);
                        }
                    } else {
                        let to = input_pos(target_rect);
                        draw_edge(&painter, *from, to, color, thickness, edge_style);
                    }
                }
            }
            let port_painter = ui.painter().with_clip_rect(scene_rect);
            for node in &project.nodes {
                if node.kind == NodeKind::TitlePage {
                    continue;
                }
                if let Some(node_rect) = rects.get(&node.id) {
                    let center = if node.kind.is_attached() {
                        let elevated = is_elevated_attached(project, node.id);
                        attached_input_pos(node_rect, elevated)
                    } else {
                        input_pos(node_rect)
                    };
                    port_painter.circle_filled(center, 6.0 * RENDER_SCALE, palette.card);
                    port_painter.circle_stroke(center, 6.0 * RENDER_SCALE, egui::Stroke::new(2.0_f32 * RENDER_SCALE, palette.node_color(node.kind)));
                }
            }
            (ports, rects, measured_layout_heights)
        });
    let mut action = context_action;
    if let Some(id) = double_clicked {
        *active_id = Some(id);
        if project.node(id).is_some_and(|node| node.kind == NodeKind::Drawing) {
            action = Some(CanvasAction::EditDrawing(id));
        } else {
            let edit_id = egui::Id::new(("inspector_content_edit", id));
            ctx.memory_mut(|m| m.request_focus(edit_id));
            if let (Some(node), Some(mut edit_state)) = (project.node(id), egui::TextEdit::load_state(&ctx, edit_id)) {
                edit_state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(node.content.chars().count()))));
                edit_state.store(&ctx, edit_id);
            }
        }
    }
    if let Some(id) = ctx.data_mut(|data| data.remove_temp::<u64>(crate::node_ui::drawing_edit_request_id())) {
        action = Some(CanvasAction::EditDrawing(id));
    }
    let (ports, rects, measured_layout_heights) = scene_response.inner;
    state.port_pos = ports;
    state.node_rects = rects;
    let canvas_transform = CanvasTransform::new(rect, state.scene_rect);
    let scene_scale = canvas_transform.scale;

    if !reading_mode {
        // Middle-order overlay sits above the Scene sublayer that hosts node cards
        // while staying below Foreground modal windows.
        let canvas_clip_rect = rect;
        let drawing_painter = ui
            .painter()
            .clone()
            .with_layer_id(egui::LayerId::new(egui::Order::Middle, egui::Id::new("canvas_drawing_overlay")))
            .with_clip_rect(canvas_clip_rect);
        let paper = theme::palette(&ctx).paper;
        let amber = egui::Color32::from_rgb(224, 164, 58);
        for node in &project.nodes {
            if node.kind != NodeKind::Drawing || node.drawing_strokes.is_empty() {
                continue;
            }
            if let Some(anchor) = project.drawing_anchor_pos(node.id) {
                let world_to_screen = |world: [f32; 2]| canvas_transform.world_to_screen(world);
                crate::node_ui::paint_drawing_strokes(&drawing_painter, anchor, &node.drawing_strokes, paper, world_to_screen, scene_scale);
                if show_structure {
                    if let Some(screen_rect) = drawing_screen_bounds(anchor, &node.drawing_strokes, world_to_screen) {
                        let path = vec![
                            screen_rect.min,
                            egui::pos2(screen_rect.max.x, screen_rect.min.y),
                            screen_rect.max,
                            egui::pos2(screen_rect.min.x, screen_rect.max.y),
                            screen_rect.min,
                        ];
                        let stroke = egui::Stroke::new(1.5_f32, amber);
                        for shape in egui::Shape::dashed_line(&path, stroke, 6.0, 4.0) {
                            drawing_painter.add(shape);
                        }
                    }
                }
            }
        }
    }
    let zoom = rect.width() / state.scene_rect.width().max(1.0) * RENDER_SCALE;
    project.zoom = zoom;
    state.last_zoom = zoom;

    let mut height_changed = false;
    for node in &project.nodes {
        if let Some(&height) = measured_layout_heights.get(&node.id) {
            if state.node_heights.get(&node.id).is_none_or(|previous| (height - previous).abs() > 2.0) {
                state.node_heights.insert(node.id, height);
                height_changed = true;
            }
        }
    }
    if height_changed {
        let heights = state.layout_heights(project, reading_mode);
        crate::layout::auto_layout_filtered(project, &heights, &hidden, reading_mode, crate::node_ui::layout_metrics());
        state.layout_signature = Some(signature);
        ctx.request_repaint();
    }

    if !reading_mode {
        if let Some(drawing_id) = (*editing_drawing_id).filter(|id| project.node(*id).is_some_and(|node| node.kind == NodeKind::Drawing)) {
            let anchor = project.drawing_anchor_pos(drawing_id).unwrap_or([0.0, 0.0]);
            let mut transform = CanvasTransform::new(rect, state.scene_rect);
            let tool_id = egui::Id::new("drawing_canvas_tool");
            let mut tool = ctx.data(|data| data.get_temp::<(usize, f32)>(tool_id)).unwrap_or((0usize, 4.0_f32));
            tool.0 = tool.0.min(crate::node_ui::DRAWING_COLORS.len() - 1);
            tool.1 = tool.1.clamp(1.0, 24.0);
            let drag_id = egui::Id::new(("drawing_canvas_drag", drawing_id));
            let mut dragging = ctx.data(|data| data.get_temp::<bool>(drag_id).unwrap_or(false));

            let paper = theme::palette(&ctx).paper;
            let mut done = false;
            let toolbar_rect = egui::Area::new(egui::Id::new("drawing_toolbar"))
                .order(egui::Order::Tooltip)
                .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
                .show(&ctx, |ui| {
                    egui::Frame::popup(ui.style()).show(ui, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(crate::i18n::t(lang, "drawing.title"));
                            for (index, color) in crate::node_ui::DRAWING_COLORS.iter().enumerate() {
                                let resolved = crate::graph::resolve_drawing_ink(*color, paper);
                                let fill = egui::Color32::from_rgba_unmultiplied(resolved[0], resolved[1], resolved[2], resolved[3]);
                                let selected = tool.0 == index;
                                let stroke = egui::Stroke::new(
                                    if selected { 2.5_f32 } else { 1.0_f32 },
                                    if selected { theme::palette(ui.ctx()).accent } else { theme::palette(ui.ctx()).border },
                                );
                                let swatch = ui.add(egui::Button::new("").fill(fill).stroke(stroke).min_size(egui::vec2(26.0, 22.0)));
                                let clicked = swatch.clicked();
                                if index == 0 {
                                    let _ = swatch.on_hover_text(crate::i18n::t(lang, "drawing.ink"));
                                    ui.label(crate::i18n::t(lang, "drawing.ink"));
                                }
                                if clicked {
                                    tool.0 = index;
                                }
                            }
                            ui.add(egui::Slider::new(&mut tool.1, 1.0..=24.0).step_by(0.5).text(crate::i18n::t(lang, "focus.drawing_width")));
                            let stroke_count = project.node(drawing_id).map(|node| node.drawing_strokes.len()).unwrap_or(0);
                            if ui.add_enabled(stroke_count > 0, egui::Button::new(crate::i18n::t(lang, "focus.drawing_undo"))).clicked() {
                                if let Some(node) = project.node_mut(drawing_id) {
                                    node.drawing_strokes.pop();
                                }
                            }
                            if ui.add_enabled(stroke_count > 0, egui::Button::new(crate::i18n::t(lang, "focus.drawing_clear"))).clicked() {
                                if let Some(node) = project.node_mut(drawing_id) {
                                    node.drawing_strokes.clear();
                                }
                            }
                            if ui.button(crate::i18n::t(lang, "drawing.done")).clicked() {
                                done = true;
                            }
                        });
                    });
                })
                .response
                .rect;

            let press_flag_id = egui::Id::new("drawing_press_in_toolbar");
            let middle_press_flag_id = egui::Id::new("drawing_middle_press_in_toolbar");
            let primary_down = ctx.input(|input| input.pointer.primary_down());
            let primary_released = ctx.input(|input| input.pointer.primary_released());
            let middle_down = ctx.input(|input| input.pointer.button_down(egui::PointerButton::Middle));
            let middle_pressed = ctx.input(|input| input.pointer.button_pressed(egui::PointerButton::Middle));
            let secondary_down = ctx.input(|input| input.pointer.secondary_down());
            let secondary_pressed = ctx.input(|input| input.pointer.secondary_pressed());
            let secondary_released = ctx.input(|input| input.pointer.secondary_released());
            let latest_pointer = ctx.input(|input| input.pointer.latest_pos());
            let mut press_in_toolbar = ctx.data(|data| data.get_temp::<bool>(press_flag_id).unwrap_or(false));
            if ctx.input(|input| input.pointer.primary_pressed()) {
                let press_origin = ctx.input(|input| input.pointer.press_origin());
                press_in_toolbar = toolbar_contains_pointer(toolbar_rect, press_origin, latest_pointer);
            }
            let mut middle_press_in_toolbar = ctx.data(|data| data.get_temp::<bool>(middle_press_flag_id).unwrap_or(false));
            if middle_pressed {
                let press_origin = ctx.input(|input| input.pointer.press_origin());
                middle_press_in_toolbar = toolbar_contains_pointer(toolbar_rect, press_origin, latest_pointer);
            }

            let input_response = egui::Area::new(egui::Id::new("drawing_input_area"))
                .order(egui::Order::Foreground)
                .fixed_pos(rect.min)
                .show(&ctx, |ui| {
                    ui.set_min_size(rect.size());
                    ui.allocate_response(rect.size(), egui::Sense::click_and_drag())
                })
                .inner;
            let mut stroke_finished = false;
            let space_down = ctx.input(|input| input.key_down(egui::Key::Space));
            let pointer_delta = ctx.input(|input| input.pointer.delta());
            let pointer_over_toolbar = latest_pointer.is_some_and(|pointer| toolbar_rect.contains(pointer));
            if drawing_scroll.y.abs() > 0.01 && !pointer_over_toolbar {
                if let Some(pointer) = latest_pointer.filter(|pointer| rect.contains(*pointer)) {
                    let next_scale = (transform.scale * (drawing_scroll.y * 0.0025).exp()).clamp(0.125, 1.0);
                    let ratio = next_scale / transform.scale;
                    if (ratio - 1.0).abs() > f32::EPSILON {
                        let world_under = transform.screen_to_world(pointer);
                        let new_center = egui::pos2(
                            world_under[0] - (pointer.x - rect.center().x) / next_scale,
                            world_under[1] - (pointer.y - rect.center().y) / next_scale,
                        );
                        state.scene_rect = egui::Rect::from_center_size(new_center, state.scene_rect.size() / ratio);
                        state.camera_transition = None;
                        transform = CanvasTransform::new(rect, state.scene_rect);
                        ctx.request_repaint();
                    }
                }
            }
            let pan_id = egui::Id::new("drawing_canvas_panning");
            let was_panning = ctx.data(|data| data.get_temp::<bool>(pan_id).unwrap_or(false));
            let mut panning = was_panning;
            let pan_gesture = (space_down && primary_down) || middle_down;
            if (space_down && primary_down && !press_in_toolbar) || (middle_down && !middle_press_in_toolbar) {
                let press_origin = ctx.input(|input| input.pointer.press_origin().or(input.pointer.latest_pos()));
                if panning || press_origin.is_some_and(|pos| rect.contains(pos)) {
                    panning = true;
                    if dragging {
                        dragging = false;
                        stroke_finished = true;
                    }
                }
            }
            if panning {
                if pan_gesture {
                    if pointer_delta != egui::Vec2::ZERO {
                        state.scene_rect = state.scene_rect.translate(-pointer_delta / transform.scale);
                    }
                    ctx.request_repaint();
                } else {
                    panning = false;
                }
            }
            if !middle_down {
                middle_press_in_toolbar = false;
            }
            ctx.data_mut(|data| data.insert_temp(middle_press_flag_id, middle_press_in_toolbar));
            ctx.data_mut(|data| data.insert_temp(pan_id, panning));
            let suppress_drawing = space_down || panning || was_panning || middle_down || secondary_down;
            let to_offset = |global: egui::Pos2| -> [f32; 2] {
                let world = transform.screen_to_world(global);
                [world[0] / RENDER_SCALE - anchor[0], world[1] / RENDER_SCALE - anchor[1]]
            };
            if !suppress_drawing && input_response.drag_started_by(egui::PointerButton::Primary) && !press_in_toolbar {
                if let Some(pointer) = input_response.interact_pointer_pos() {
                    let offset = to_offset(pointer);
                    if let Some(node) = project.node_mut(drawing_id) {
                        node.drawing_strokes.push(crate::graph::DrawingStroke {
                            color: crate::node_ui::DRAWING_COLORS[tool.0],
                            width: tool.1,
                            points: vec![offset],
                        });
                    }
                    dragging = true;
                    ctx.request_repaint();
                }
            }
            if !suppress_drawing && input_response.dragged_by(egui::PointerButton::Primary) && dragging {
                if let Some(pointer) = input_response.interact_pointer_pos() {
                    let next = to_offset(pointer);
                    if let Some(node) = project.node_mut(drawing_id) {
                        if let Some(stroke) = node.drawing_strokes.last_mut() {
                            let last = stroke.points.last().copied().unwrap_or(next);
                            let dx = next[0] - last[0];
                            let dy = next[1] - last[1];
                            if dx * dx + dy * dy > 0.25 {
                                stroke.points.push(next);
                                ctx.request_repaint();
                            }
                        }
                    }
                }
            }
            if !suppress_drawing && input_response.clicked_by(egui::PointerButton::Primary) && !press_in_toolbar {
                if let Some(pointer) = input_response.interact_pointer_pos() {
                    let offset = to_offset(pointer);
                    if let Some(node) = project.node_mut(drawing_id) {
                        node.drawing_strokes.push(crate::graph::DrawingStroke {
                            color: crate::node_ui::DRAWING_COLORS[tool.0],
                            width: tool.1,
                            points: vec![offset],
                        });
                    }
                    stroke_finished = true;
                    ctx.request_repaint();
                }
            }
            let eraser_active_id = egui::Id::new(("drawing_eraser_active", drawing_id));
            let eraser_erased_id = egui::Id::new(("drawing_eraser_erased", drawing_id));
            let mut eraser_active = ctx.data(|data| data.get_temp::<bool>(eraser_active_id).unwrap_or(false));
            let mut eraser_erased = ctx.data(|data| data.get_temp::<bool>(eraser_erased_id).unwrap_or(false));
            if secondary_pressed {
                let press_origin = ctx.input(|input| input.pointer.press_origin());
                let origin = press_origin.or(latest_pointer);
                eraser_active = !toolbar_contains_pointer(toolbar_rect, press_origin, latest_pointer) && origin.is_some_and(|pos| rect.contains(pos));
                eraser_erased = false;
            }
            if eraser_active && (secondary_down || secondary_pressed) {
                if let Some(pointer) = latest_pointer.filter(|pointer| rect.contains(*pointer)) {
                    let offset = to_offset(pointer);
                    let radius = 12.0 / (transform.scale * RENDER_SCALE).max(0.001);
                    if let Some(node) = project.node_mut(drawing_id) {
                        if erase_strokes_near(&mut node.drawing_strokes, offset, radius) {
                            eraser_erased = true;
                            ctx.request_repaint();
                        }
                    }
                }
            }
            if eraser_active && (!secondary_down || secondary_released) {
                eraser_active = false;
                if eraser_erased {
                    stroke_finished = true;
                    eraser_erased = false;
                }
            }
            ctx.data_mut(|data| data.insert_temp(eraser_active_id, eraser_active));
            ctx.data_mut(|data| data.insert_temp(eraser_erased_id, eraser_erased));
            let was_dragging = dragging;
            if !primary_down || input_response.drag_stopped() {
                dragging = false;
            }
            if was_dragging && !dragging {
                stroke_finished = true;
            }
            ctx.data_mut(|data| data.insert_temp(drag_id, dragging));
            if primary_released || !primary_down {
                press_in_toolbar = false;
            }
            ctx.data_mut(|data| data.insert_temp(press_flag_id, press_in_toolbar));

            ctx.data_mut(|data| data.insert_temp(tool_id, tool));
            if stroke_finished {
                action = Some(CanvasAction::DrawingStrokeFinished);
            }
            if done {
                *editing_drawing_id = None;
            }
        }
    }
    action
}

fn toolbar_contains_pointer(toolbar_rect: egui::Rect, press_origin: Option<egui::Pos2>, latest_pos: Option<egui::Pos2>) -> bool {
    press_origin.or(latest_pos).is_some_and(|point| toolbar_rect.contains(point))
}

fn point_segment_distance_sq(point: [f32; 2], start: [f32; 2], end: [f32; 2]) -> f32 {
    let dx = end[0] - start[0];
    let dy = end[1] - start[1];
    let length_sq = dx * dx + dy * dy;
    let t = if length_sq <= f32::EPSILON { 0.0 } else { (((point[0] - start[0]) * dx + (point[1] - start[1]) * dy) / length_sq).clamp(0.0, 1.0) };
    let nearest_x = start[0] + dx * t;
    let nearest_y = start[1] + dy * t;
    let delta_x = point[0] - nearest_x;
    let delta_y = point[1] - nearest_y;
    delta_x * delta_x + delta_y * delta_y
}

fn stroke_hit_by_point(stroke: &crate::graph::DrawingStroke, point: [f32; 2], radius: f32) -> bool {
    if stroke.points.is_empty() {
        return false;
    }
    let threshold = radius + stroke.width.max(0.5) * 0.5;
    let threshold_sq = threshold * threshold;
    if stroke.points.len() == 1 {
        let delta_x = point[0] - stroke.points[0][0];
        let delta_y = point[1] - stroke.points[0][1];
        return delta_x * delta_x + delta_y * delta_y <= threshold_sq;
    }
    stroke.points.windows(2).any(|segment| point_segment_distance_sq(point, segment[0], segment[1]) <= threshold_sq)
}

fn erase_strokes_near(strokes: &mut Vec<crate::graph::DrawingStroke>, point: [f32; 2], radius: f32) -> bool {
    let before = strokes.len();
    strokes.retain(|stroke| !stroke_hit_by_point(stroke, point, radius));
    strokes.len() != before
}

fn attached_clusters(project: &LoreCraftProject, hidden: &HashSet<u64>) -> Vec<(u64, Vec<u64>)> {
    let mut clusters = Vec::new();
    for parent in &project.nodes {
        if hidden.contains(&parent.id) {
            continue;
        }
        let children: Vec<u64> = parent
            .outputs
            .iter()
            .filter_map(|port| port.target)
            .filter(|target_id| !hidden.contains(target_id) && project.node(*target_id).is_some_and(|target| target.kind.is_attached()))
            .collect();
        if !children.is_empty() {
            clusters.push((parent.id, children));
        }
    }
    clusters
}

fn non_attached_children(project: &LoreCraftProject, parent_id: u64, hidden: &HashSet<u64>) -> Vec<u64> {
    let Some(parent) = project.node(parent_id) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    parent
        .outputs
        .iter()
        .filter_map(|port| port.target)
        .filter(|target_id| {
            !hidden.contains(target_id) && seen.insert(*target_id) && project.node(*target_id).is_some_and(|target| !target.kind.is_attached())
        })
        .collect()
}

fn split_structure_children(project: &LoreCraftProject, parent_id: u64, hidden: &HashSet<u64>) -> (Option<u64>, Vec<u64>, Vec<u64>) {
    let children = non_attached_children(project, parent_id, hidden);
    let parent = project.node(parent_id);
    let parallel_acts = parent.is_some_and(|parent| parent.kind == NodeKind::TitlePage) && children.len() >= 2;
    if parallel_acts {
        return (None, Vec::new(), children);
    }
    let spine = parent.and_then(|parent| project.spine_child(parent, &children));
    let sides = children.into_iter().filter(|child| Some(*child) != spine).collect();
    (spine, sides, Vec::new())
}

fn spine_clusters(project: &LoreCraftProject, hidden: &HashSet<u64>) -> Vec<Vec<u64>> {
    let visible: HashSet<u64> =
        project.nodes.iter().filter(|node| !hidden.contains(&node.id) && !node.kind.is_attached()).map(|node| node.id).collect();
    let mut next: HashMap<u64, u64> = HashMap::new();
    let mut has_spine_parent: HashSet<u64> = HashSet::new();
    for node in &project.nodes {
        if !visible.contains(&node.id) {
            continue;
        }
        let (spine, _, _) = split_structure_children(project, node.id, hidden);
        if let Some(child) = spine.filter(|child| visible.contains(child)) {
            next.insert(node.id, child);
            has_spine_parent.insert(child);
        }
    }
    let mut claimed = HashSet::new();
    let mut clusters = Vec::new();
    for node in &project.nodes {
        if !visible.contains(&node.id) || has_spine_parent.contains(&node.id) || claimed.contains(&node.id) {
            continue;
        }
        let mut chain = Vec::new();
        let mut current = Some(node.id);
        while let Some(id) = current {
            if !visible.contains(&id) || !claimed.insert(id) {
                break;
            }
            chain.push(id);
            current = next.get(&id).copied();
        }
        if !chain.is_empty() {
            clusters.push(chain);
        }
    }
    clusters
}

fn side_clusters(project: &LoreCraftProject, hidden: &HashSet<u64>) -> Vec<(u64, Vec<u64>)> {
    let mut clusters = Vec::new();
    for parent in &project.nodes {
        if hidden.contains(&parent.id) || parent.kind.is_attached() {
            continue;
        }
        let (_, sides, _) = split_structure_children(project, parent.id, hidden);
        if !sides.is_empty() {
            clusters.push((parent.id, sides));
        }
    }
    clusters
}

fn side_branch_subtree_ids(project: &LoreCraftProject, root_id: u64, hidden: &HashSet<u64>) -> Vec<u64> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    let mut stack = vec![root_id];
    while let Some(id) = stack.pop() {
        if hidden.contains(&id) || !seen.insert(id) {
            continue;
        }
        let Some(node) = project.node(id) else {
            continue;
        };
        // Attached annotations are drawn as their own amber zone and never belong
        // to a side-branch subtree zone.
        if node.kind.is_attached() {
            continue;
        }
        ids.push(id);
        for target in node.outputs.iter().filter_map(|port| port.target) {
            stack.push(target);
        }
    }
    ids
}

fn structure_node_rect(project: &LoreCraftProject, heights: &HashMap<u64, f32>, id: u64) -> Option<egui::Rect> {
    let node = project.node(id)?;
    let width = node.width.clamp(160.0, 720.0).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 }) * RENDER_SCALE;
    let height = heights.get(&node.id).copied().unwrap_or(crate::layout::DEFAULT_CARD_H) * RENDER_SCALE;
    Some(egui::Rect::from_min_size(egui::pos2(node.pos[0] * RENDER_SCALE, node.pos[1] * RENDER_SCALE), egui::vec2(width, height)))
}

fn structure_zone_bounds(project: &LoreCraftProject, heights: &HashMap<u64, f32>, ids: &[u64]) -> Option<egui::Rect> {
    let mut bounds: Option<egui::Rect> = None;
    for &id in ids {
        let Some(rect) = structure_node_rect(project, heights, id) else {
            continue;
        };
        bounds = Some(match bounds {
            Some(existing) => existing.union(rect),
            None => rect,
        });
    }
    bounds.map(|bounds| bounds.expand(12.0 * RENDER_SCALE))
}

fn is_elevated_attached(project: &LoreCraftProject, target_id: u64) -> bool {
    let Some(parent_id) = project.parent_of(target_id) else {
        return false;
    };
    let Some(parent) = project.node(parent_id) else {
        return false;
    };
    let mut seen = 0usize;
    for output in &parent.outputs {
        let Some(target) = output.target.and_then(|id| project.node(id)) else {
            continue;
        };
        if !target.kind.is_attached() {
            continue;
        }
        if target.id == target_id {
            return seen > 0;
        }
        seen += 1;
    }
    false
}

fn draw_structure_clusters(
    painter: &egui::Painter,
    project: &LoreCraftProject,
    heights: &HashMap<u64, f32>,
    hidden: &HashSet<u64>,
    lang: crate::i18n::Lang,
) {
    let font = egui::FontId::proportional(11.0 * RENDER_SCALE);
    let draw_zone = |ids: &[u64], color: egui::Color32, alpha: u8, label: &str| {
        let Some(padded) = structure_zone_bounds(project, heights, ids) else {
            return;
        };
        let fill = egui::Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), alpha);
        let stroke = egui::Stroke::new(1.5 * RENDER_SCALE, color);
        painter.rect_filled(padded, egui::CornerRadius::same((6.0 * RENDER_SCALE) as u8), fill);
        painter.rect_stroke(padded, egui::CornerRadius::same((6.0 * RENDER_SCALE) as u8), stroke, egui::StrokeKind::Inside);
        painter.text(
            egui::pos2(padded.left() + 4.0 * RENDER_SCALE, padded.top() - 4.0 * RENDER_SCALE),
            egui::Align2::LEFT_BOTTOM,
            label,
            font.clone(),
            color,
        );
    };

    let palette = crate::theme::palette(painter.ctx());
    let spine_color = palette.node_color(NodeKind::Chapter);
    let branch_color = palette.node_color(NodeKind::Quest);
    let attached_color = palette.node_color(NodeKind::Comment);

    // 1. Blue/indigo zone per independent spine / parallel Chapter act (Story Spine)
    let spine_label = crate::i18n::t(lang, "create.group_spine");
    for chain in spine_clusters(project, hidden) {
        draw_zone(&chain, spine_color, 26, spine_label);
    }

    // 2. Purple/teal zone per individual side-branch subtree (clean per-branch wrapping)
    let branch_label = crate::i18n::t(lang, "create.group_branch");
    for (_parent_id, sides) in side_clusters(project, hidden) {
        for side_id in sides {
            let subtree = side_branch_subtree_ids(project, side_id, hidden);
            draw_zone(&subtree, branch_color, 28, branch_label);
        }
    }

    // 3. Amber zone per parent's own Attached cluster (both Comment and Material)
    let attached_label = crate::i18n::t(lang, "create.group_attached");
    for (_parent_id, children) in attached_clusters(project, hidden) {
        draw_zone(&children, attached_color, 30, attached_label);
    }
}

#[cfg(test)]
mod structure_tests {
    use super::*;
    use crate::graph::NodeKind;

    #[test]
    fn drawing_stroke_bounds_wrap_non_empty_strokes_with_padding() {
        let stroke = crate::graph::DrawingStroke { color: [30, 32, 36, 255], width: 4.0, points: vec![[0.0, 0.0], [40.0, -10.0]] };
        let bounds = crate::node_ui::drawing_stroke_bounds([10.0, 20.0], std::slice::from_ref(&stroke), 8.0).unwrap();
        assert!((bounds.min.x - 2.0).abs() < 0.001);
        assert!((bounds.min.y - 2.0).abs() < 0.001);
        assert!((bounds.max.x - 58.0).abs() < 0.001);
        assert!((bounds.max.y - 28.0).abs() < 0.001);
        let empty = crate::graph::DrawingStroke { points: Vec::new(), ..stroke };
        assert!(crate::node_ui::drawing_stroke_bounds([10.0, 20.0], &[empty], 8.0).is_none());
    }

    #[test]
    fn eraser_removes_only_strokes_within_hit_radius() {
        let mut strokes = vec![
            crate::graph::DrawingStroke { color: [0, 0, 0, 255], width: 4.0, points: vec![[0.0, 0.0], [100.0, 0.0]] },
            crate::graph::DrawingStroke { color: [0, 0, 0, 255], width: 4.0, points: vec![[50.0, 80.0]] },
        ];
        assert!(!erase_strokes_near(&mut strokes, [50.0, 20.0], 8.0));
        assert_eq!(strokes.len(), 2);
        assert!(erase_strokes_near(&mut strokes, [50.0, 9.0], 8.0));
        assert_eq!(strokes.len(), 1);
        assert_eq!(strokes[0].points, vec![[50.0, 80.0]]);
    }

    #[test]
    fn canvas_transform_roundtrips_world_and_screen_coordinates() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 600.0));
        let scene_rect = egui::Rect::from_min_size(egui::pos2(-120.0, -60.0), egui::vec2(1200.0, 800.0));
        let transform = CanvasTransform::new(rect, scene_rect);
        let world = [345.0, 278.0];
        let screen = transform.world_to_screen(world);
        let roundtrip = transform.screen_to_world(screen);
        assert!((roundtrip[0] - world[0]).abs() < 0.001);
        assert!((roundtrip[1] - world[1]).abs() < 0.001);
    }

    #[test]
    fn drawing_overlay_bounds_use_the_same_transform_as_strokes() {
        let rect = egui::Rect::from_min_size(egui::pos2(10.0, 20.0), egui::vec2(800.0, 600.0));
        let scene_rect = egui::Rect::from_min_size(egui::pos2(-120.0, -60.0), egui::vec2(1200.0, 800.0));
        let transform = CanvasTransform::new(rect, scene_rect);
        let stroke = crate::graph::DrawingStroke { color: [30, 32, 36, 255], width: 4.0, points: vec![[0.0, 0.0], [40.0, -10.0]] };
        let bounds = drawing_screen_bounds([10.0, 20.0], std::slice::from_ref(&stroke), |world| transform.world_to_screen(world)).unwrap();
        let expected_min = transform.world_to_screen([(10.0 - 8.0) * RENDER_SCALE, (10.0 - 8.0) * RENDER_SCALE]);
        let expected_max = transform.world_to_screen([(10.0 + 40.0 + 8.0) * RENDER_SCALE, (20.0 + 0.0 + 8.0) * RENDER_SCALE]);
        assert!((bounds.min - expected_min).length() < 0.001);
        assert!((bounds.max - expected_max).length() < 0.001);
    }

    #[test]
    fn drawing_toolbar_blocks_pointer_presses_inside_its_rect() {
        let toolbar = egui::Rect::from_min_size(egui::pos2(100.0, 10.0), egui::vec2(300.0, 50.0));
        assert!(toolbar_contains_pointer(toolbar, Some(toolbar.center()), None));
        assert!(!toolbar_contains_pointer(toolbar, Some(egui::pos2(50.0, 50.0)), None));
        assert!(toolbar_contains_pointer(toolbar, None, Some(toolbar.center())));
    }

    #[test]
    fn material_and_comment_share_parent_attached_cluster() {
        let mut project = LoreCraftProject::new_empty("Structure");
        let parent = project.add_node(NodeKind::Scene, "Scene", [0.0, 0.0]);
        let comment = project.add_typed_branch(parent, NodeKind::Comment, 300.0, "Note", "Note").expect("comment branch");
        let material = project.add_typed_branch(parent, NodeKind::Material, 500.0, "Image", "Image").expect("material branch");
        let clusters = attached_clusters(&project, &HashSet::new());
        let (_, children) = clusters.iter().find(|(id, _)| *id == parent).expect("parent cluster");
        assert!(children.contains(&comment));
        assert!(children.contains(&material));
        let second_elevated = is_elevated_attached(&project, comment) ^ is_elevated_attached(&project, material);
        assert!(second_elevated, "one attached sibling uses the elevated bus");
    }

    #[test]
    fn parallel_title_acts_have_separate_spines_and_no_side_cluster() {
        let mut project = LoreCraftProject::new_empty("Structure");
        let title = project.nodes[0].id;
        let act_one = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Act", "Act I").expect("first act");
        let act_two = project.add_typed_branch(title, NodeKind::Chapter, 300.0, "Act", "Act II").expect("second act");
        let hidden = HashSet::new();
        assert!(side_clusters(&project, &hidden).iter().all(|(parent, _)| *parent != title));
        let spines = spine_clusters(&project, &hidden);
        assert!(spines.iter().any(|chain| chain.contains(&act_one) && !chain.contains(&act_two)));
        assert!(spines.iter().any(|chain| chain.contains(&act_two) && !chain.contains(&act_one)));
    }

    #[test]
    fn side_clusters_exclude_spine_and_attached_children() {
        let mut project = LoreCraftProject::new_empty("Structure");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).expect("initial scene").id;
        let spine = project.add_typed_branch(scene, NodeKind::Scene, 300.0, "Branch", "Next").expect("spine child");
        let side = project.add_typed_branch(scene, NodeKind::Quest, 300.0, "Branch", "Side").expect("side child");
        let note = project.add_typed_branch(scene, NodeKind::Comment, 300.0, "Branch", "Note").expect("attached child");
        let hidden = HashSet::new();
        let sides = side_clusters(&project, &hidden);
        let (_, children) = sides.iter().find(|(parent, _)| *parent == scene).expect("scene side cluster");
        assert!(children.contains(&side));
        assert!(!children.contains(&spine));
        assert!(!children.contains(&note));
        let spines = spine_clusters(&project, &hidden);
        assert!(spines.iter().any(|chain| chain.contains(&scene) && chain.contains(&spine) && !chain.contains(&side) && !chain.contains(&note)));
    }

    #[test]
    fn side_branch_zones_wrap_their_own_subtree_without_overlapping_siblings_or_gameplay_wing() {
        let mut project = LoreCraftProject::new_empty("Structure");
        let scene = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).expect("initial scene").id;
        project.node_mut(scene).expect("scene node").gameplay_note = Some("A tall gameplay wing".into());
        let quest = project.add_typed_branch(scene, NodeKind::Quest, 300.0, "Branch", "Quest").expect("quest");
        let quest_end = project.add_typed_branch(quest, NodeKind::End, 300.0, "Branch", "End").expect("quest end");
        let todo = project.add_typed_branch(scene, NodeKind::Todo, 300.0, "Branch", "Todo").expect("todo");
        let todo_end = project.add_typed_branch(todo, NodeKind::End, 300.0, "Branch", "End").expect("todo end");
        let heights = HashMap::new();
        crate::layout::auto_layout(&mut project, false, crate::node_ui::layout_metrics());
        let hidden = HashSet::new();
        let sides = side_clusters(&project, &hidden);
        let (_, roots) = sides.iter().find(|(parent, _)| *parent == scene).expect("scene side branches");
        assert!(roots.contains(&quest) && roots.contains(&todo));
        let quest_ids = side_branch_subtree_ids(&project, quest, &hidden);
        let todo_ids = side_branch_subtree_ids(&project, todo, &hidden);
        assert!(quest_ids.contains(&quest) && quest_ids.contains(&quest_end));
        assert!(todo_ids.contains(&todo) && todo_ids.contains(&todo_end));
        let quest_zone = structure_zone_bounds(&project, &heights, &quest_ids).expect("quest zone");
        let todo_zone = structure_zone_bounds(&project, &heights, &todo_ids).expect("todo zone");
        assert!(!quest_zone.intersects(todo_zone), "sibling side-branch zones must not overlap: {quest_zone:?} vs {todo_zone:?}");
        let scene_node = project.node(scene).expect("scene");
        let width = scene_node.width.clamp(160.0, 720.0) * RENDER_SCALE;
        let wing_left = scene_node.pos[0] * RENDER_SCALE + width + crate::node_ui::WING_GAP * RENDER_SCALE;
        let wing_top = scene_node.pos[1] * RENDER_SCALE;
        let wing_height = crate::node_ui::wing_height(scene_node.gameplay_note.as_deref().unwrap_or_default()) * RENDER_SCALE;
        let wing = egui::Rect::from_min_size(egui::pos2(wing_left, wing_top), egui::vec2(crate::node_ui::WING_W * RENDER_SCALE, wing_height));
        assert!(!quest_zone.intersects(wing), "quest zone must not swallow the gameplay wing: {quest_zone:?} vs {wing:?}");
        assert!(!todo_zone.intersects(wing), "todo zone must not swallow the gameplay wing: {todo_zone:?} vs {wing:?}");
        let quest_end_rect = structure_node_rect(&project, &heights, quest_end).expect("quest end rect");
        let todo_end_rect = structure_node_rect(&project, &heights, todo_end).expect("todo end rect");
        assert!(quest_zone.contains_rect(quest_end_rect), "quest zone must wrap its subtree descendants");
        assert!(todo_zone.contains_rect(todo_end_rect), "todo zone must wrap its subtree descendants");
    }

    #[test]
    fn winged_node_layout_uses_measured_extent_before_attached_comment() {
        use crate::node_ui::{show_node_content, show_wing, NodeContentContext, WingContent, RENDER_SCALE, WING_GAP, WING_W};
        let mut project = LoreCraftProject::new_empty("Wings");
        let globe = project.nodes.iter().find(|node| node.kind == NodeKind::Scene).unwrap().id;
        {
            let globe_node = project.node_mut(globe).unwrap();
            globe_node.lore_note = Some(
                "Every unfinished draft leaves a door in the margin. Inky follows the pull of the page; Lora records every jump so they can find their way home."
                    .into(),
            );
            globe_node.reference_note =
                Some("Candlelit Globe stage, ink-stained margins, Lake Geneva rain, a Yalta study with a rifle on the wall.".into());
            globe_node.gameplay_note = Some(
                "Choose whether to hunt the missing quill, check the Geneva storm scene, or keep following the spine toward Yalta. Each stop changes Inky's focus and Lora's trust."
                    .into(),
            );
        }
        let comment = project.add_typed_branch(globe, NodeKind::Comment, 300.0, "Branch", "Comment 2").unwrap();
        let side = project.add_typed_branch(globe, NodeKind::Quest, 300.0, "Branch", "Quest 1").unwrap();
        let next = project.add_typed_branch(globe, NodeKind::Scene, 300.0, "Branch", "Lake Geneva, 1816").unwrap();
        let characters = project.characters.clone();
        let lang = crate::i18n::Lang::En;
        let mut card_height = 0.0_f32;
        let mut max_height = 0.0_f32;
        let ctx = egui::Context::default();
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let globe_node = project.node_mut(globe).unwrap();
                let width = globe_node.width.clamp(160.0, 720.0).max(if globe_node.kind == NodeKind::Chapter { 320.0 } else { 0.0 });
                let node_rect = egui::Rect::from_min_size(egui::pos2(0.0, 0.0), egui::vec2(width * RENDER_SCALE, 1_000_000.0));
                let attached_ports: HashSet<u64> =
                    globe_node.outputs.iter().filter(|port| port.target == Some(comment)).map(|port| port.id).collect();
                let spine_ports: HashSet<u64> = globe_node.outputs.iter().filter(|port| port.target == Some(next)).map(|port| port.id).collect();
                let mut ports = HashMap::new();
                let mut active_id = None;
                let mut measured = egui::Rect::NOTHING;
                ui.allocate_new_ui(egui::UiBuilder::new().max_rect(node_rect), |ui| {
                    show_node_content(
                        ui,
                        globe_node,
                        NodeContentContext {
                            characters: &characters,
                            is_active: false,
                            is_primary_option: false,
                            spine_ports: &spine_ports,
                            attached_ports: &attached_ports,
                            lang,
                            jump_title: None,
                            project_path: None,
                            playing_audio_id: None,
                        },
                        &mut active_id,
                        &mut ports,
                    );
                    measured = ui.min_rect();
                });
                card_height = measured.height();
                max_height = measured.height();
                let palette = crate::theme::palette(ui.ctx());
                let mut double_clicked = None;
                let wing_width = WING_W * RENDER_SCALE;
                let wing_height = |text: &str| crate::node_ui::wing_height(text) * RENDER_SCALE;
                let left_x = (-WING_GAP - WING_W) * RENDER_SCALE;
                let right_x = (width + WING_GAP) * RENDER_SCALE;
                let top_y = 0.0;
                let mut left_y = top_y;
                let lore_note = globe_node.lore_note.as_deref().unwrap_or_default();
                let h = wing_height(lore_note);
                let r = show_wing(
                    ui,
                    WingContent {
                        rect: egui::Rect::from_min_size(egui::pos2(left_x, left_y), egui::vec2(wing_width, h)),
                        title: crate::i18n::t(lang, "comp.lore"),
                        text: lore_note,
                        color: palette.node_color(NodeKind::Lore),
                    },
                    &mut active_id,
                    globe,
                    "lore",
                    &mut double_clicked,
                );
                max_height = max_height.max(r.max.y - top_y);
                left_y = r.max.y + 6.0 * RENDER_SCALE;
                let reference_note = globe_node.reference_note.as_deref().unwrap_or_default();
                let h = wing_height(reference_note);
                let r = show_wing(
                    ui,
                    WingContent {
                        rect: egui::Rect::from_min_size(egui::pos2(left_x, left_y), egui::vec2(wing_width, h)),
                        title: crate::i18n::t(lang, "comp.reference"),
                        text: reference_note,
                        color: palette.node_color(NodeKind::Jump),
                    },
                    &mut active_id,
                    globe,
                    "ref",
                    &mut double_clicked,
                );
                max_height = max_height.max(r.max.y - top_y);
                let gameplay_note = globe_node.gameplay_note.as_deref().unwrap_or_default();
                let h = wing_height(gameplay_note);
                let r = show_wing(
                    ui,
                    WingContent {
                        rect: egui::Rect::from_min_size(egui::pos2(right_x, top_y), egui::vec2(wing_width, h)),
                        title: crate::i18n::t(lang, "comp.gameplay"),
                        text: gameplay_note,
                        color: palette.node_color(NodeKind::Quest),
                    },
                    &mut active_id,
                    globe,
                    "gameplay",
                    &mut double_clicked,
                );
                max_height = max_height.max(r.max.y - top_y);
            });
        });
        let painted_extent = max_height / RENDER_SCALE;
        let mut state = CanvasState::default();
        state.node_heights.insert(globe, painted_extent);
        state.node_heights.insert(comment, 130.0);
        let heights = state.layout_heights(&project, false);
        assert!(
            (heights[&globe] - painted_extent).abs() < 0.01,
            "layout height {} must match painted extent {painted_extent} (card {})",
            heights[&globe],
            card_height / RENDER_SCALE
        );
        crate::layout::auto_layout_with_heights(&mut project, &heights, false, crate::node_ui::layout_metrics());
        let globe_node = project.node(globe).unwrap();
        let comment_node = project.node(comment).unwrap();
        let next_node = project.node(next).unwrap();
        let side_node = project.node(side).unwrap();
        let attached_bottom = (globe_node.pos[1] + painted_extent).max(comment_node.pos[1] + heights[&comment]);
        assert_eq!(side_node.pos[1], attached_bottom + 40.0);
        let side_height = heights.get(&side).copied().unwrap_or(crate::layout::DEFAULT_CARD_H).max(crate::layout::DEFAULT_CARD_H);
        let side_bottom = side_node.pos[1] + side_height;
        assert_eq!(
            next_node.pos[1],
            attached_bottom.max(side_bottom) + 64.0,
            "spine must clear both attached cards and the side branch before the next V_GAP"
        );
        let globe_width = globe_node.width.clamp(160.0, 720.0);
        assert!(side_node.pos[0] > globe_node.pos[0] + globe_width, "side branch must start to the right of the spine");
        assert_eq!(side_node.pos[0], globe_node.pos[0] + globe_width + 48.0, "side branch aligns with H_GAP from globe");
    }
}
