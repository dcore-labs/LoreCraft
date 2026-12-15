use crate::graph::LoreCraftProject;
use crate::i18n::{t, Lang};
use eframe::egui;

#[derive(Default)]
pub struct PlaytestState {
    pub open: bool,
    pub start_id: Option<u64>,
    pub current_id: Option<u64>,
    pub history: Vec<u64>,
}

impl PlaytestState {
    pub fn start(&mut self, start_id: u64) {
        self.open = true;
        self.start_id = Some(start_id);
        self.current_id = Some(start_id);
        self.history.clear();
    }
}

pub fn show(
    ctx: &egui::Context,
    project: &LoreCraftProject,
    state: &mut PlaytestState,
    lang: Lang,
) -> Option<u64> {
    if !state.open {
        return None;
    }

    let mut open = state.open;
    let mut jump_to: Option<u64> = None;

    egui::Window::new(t(lang, "playtest.title"))
        .id(egui::Id::new("playtest_window"))
        .order(egui::Order::Foreground)
        .open(&mut open)
        .default_size([640.0, 500.0])
        .collapsible(false)
        .show(ctx, |ui| {
            let node = state.current_id.and_then(|id| project.node(id));
            match &node {
                Some(n) => {
                    ui.label(format!(
                        "{}: {}",
                        t(lang, "playtest.step"),
                        state.history.len() + 1
                    ));

                    ui.horizontal(|ui| {
                        if ui
                            .add_enabled(
                                !state.history.is_empty(),
                                egui::Button::new(t(lang, "playtest.back")),
                            )
                            .clicked()
                        {
                            if let Some(prev_id) = state.history.pop() {
                                state.current_id = Some(prev_id);
                            }
                        }
                        if ui.button(t(lang, "playtest.restart")).clicked() {
                            state.current_id = state.start_id;
                            state.history.clear();
                        }
                        if ui.button(t(lang, "playtest.open_editor")).clicked() {
                            jump_to = Some(n.id);
                        }
                    });

                    ui.separator();

                    egui::ScrollArea::vertical()
                        .max_height(280.0)
                        .show(ui, |ui| {
                            ui.colored_label(n.kind.clone().color(), "●");
                            ui.heading(&n.title);
                            ui.add(egui::Label::new(&n.content).wrap());
                        });

                    ui.separator();

                    ui.horizontal(|ui| {
                        for output in &n.outputs {
                            if let Some(tid) = output.target {
                                let target = project.node(tid);
                                let target_title =
                                    target.as_ref().map(|n| n.title.as_str()).unwrap_or("...");
                                let label = if output.label.trim().is_empty() {
                                    target_title.to_string()
                                } else {
                                    format!("{} -> {}", output.label, target_title)
                                };

                                if ui.button(&label).clicked() {
                                    state.history.push(n.id);
                                    state.current_id = Some(tid);
                                }
                            }
                        }
                    });

                    if n.outputs.iter().all(|o| o.target.is_none()) {
                        ui.weak(t(lang, "playtest.end"));
                    }
                }
                None => {
                    ui.label(t(lang, "playtest.missing"));
                }
            }
        });

    if jump_to.is_some() {
        open = false;
    }

    state.open = open;
    jump_to
}
