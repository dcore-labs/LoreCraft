use crate::graph::NodeKind;
use crate::i18n::Lang;

pub fn starter_story_icons() -> (Vec<u32>, Vec<u32>) {
    let mut compass = vec![0; crate::characters::ICON_SIZE * crate::characters::ICON_SIZE];
    let mut lantern = compass.clone();
    for y in 1_usize..15 {
        for x in 1_usize..15 {
            let distance = x.abs_diff(7) + y.abs_diff(7);
            if distance <= 6 {
                set_icon_pixel(&mut compass, x, y, if distance == 6 { 0xFFE9B85B } else { 0xFF183544 });
            }
        }
    }
    for offset in 1..6 {
        set_icon_pixel(&mut compass, 7 - offset, 7, 0xFFE87555);
        set_icon_pixel(&mut compass, 7 + offset, 7, 0xFFF4E6B1);
    }
    set_icon_pixel(&mut compass, 7, 7, 0xFFE9B85B);

    for y in 2..14 {
        for x in 3..13 {
            if (5..=10).contains(&x) && (3..=8).contains(&y) {
                set_icon_pixel(&mut lantern, x, y, 0xFF26313C);
            }
            if (5..=9).contains(&x) && (4..=8).contains(&y) {
                set_icon_pixel(&mut lantern, x, y, 0xFFC88967);
            }
            if (4..=10).contains(&x) && (9..=13).contains(&y) {
                set_icon_pixel(&mut lantern, x, y, 0xFF00AA8C);
            }
        }
    }
    for y in 4..9 {
        set_icon_pixel(&mut lantern, 12, y, 0xFFF2B84B);
    }
    set_icon_pixel(&mut lantern, 12, 6, 0xFFFFE6A3);
    (compass, lantern)
}

fn set_icon_pixel(icon: &mut [u32], x: usize, y: usize, color: u32) {
    if let Some(pixel) = icon.get_mut(y * crate::characters::ICON_SIZE + x) {
        *pixel = color;
    }
}

pub fn insert_skeleton_for(kind: NodeKind, content: &mut String, lang: Lang) {
    let tpl = match (kind, lang) {
        (NodeKind::TitlePage
        | NodeKind::Todo
        | NodeKind::State
        | NodeKind::Chapter
        | NodeKind::Option
        | NodeKind::Dialogue
        | NodeKind::Jump
        | NodeKind::Comment
        | NodeKind::Material
        | NodeKind::Drawing, _) => "",
        (NodeKind::Scene, Lang::En) => {
            "[LOCATION & MOOD]\nWhere does the scene happen, and what does the player feel?\n\n[EVENT]\nWhat happens here?\n\n[HOOKS]\nWhere does this lead next?\n"
        }
        (NodeKind::Scene, Lang::Ru) => {
            "[ЛОКАЦИЯ И АТМОСФЕРА]\nГде происходит сцена и что чувствует игрок?\n\n[СОБЫТИЕ]\nЧто здесь случается?\n\n[ЗАЦЕПКИ]\nКуда ведёт сцена дальше?\n"
        }
        (NodeKind::Scene, Lang::Es) => {
            "[UBICACIÓN Y ATMÓSFERA]\n¿Dónde ocurre la escena y qué siente el jugador?\n\n[EVENTO]\n¿Qué sucede aquí?\n\n[GANCHOS]\n¿Hacia dónde lleva los siguientes pasos?\n"
        }
        (NodeKind::Quest, Lang::En) => {
            "[HOOK]\nWho gives the quest and what is the problem?\n\n[OBJECTIVE]\nWhat must the player do?\n\n[CHOICES]\nWhat paths or twists are possible?\n\n[REWARD / OUTCOME]\nHow does it end?\n"
        }
        (NodeKind::Quest, Lang::Ru) => {
            "[ЗАВЯЗКА]\nКто даёт квест и в чём проблема?\n\n[ЦЕЛЬ ИГРОКА]\nЧто нужно сделать?\n\n[ВЫБОР И РАЗВИЛКИ]\nКакие есть пути решения?\n\n[НАГРАДА / ИСХОД]\nЧем всё заканчивается?\n"
        }
        (NodeKind::Quest, Lang::Es) => {
            "[GANCHO]\n¿Quién da la misión y cuál es el problema?\n\n[OBJETIVO]\n¿Qué debe hacer el jugador?\n\n[ELECCIONES]\n¿Qué caminos o giros son posibles?\n\n[RECOMPENSA / RESULTADO]\n¿Cómo termina?\n"
        }
        (NodeKind::Choice, Lang::En) => {
            "[NPC STATE]\nMood, goal, and hidden motive.\n\n[LINES]\n- NPC: ...\n- Player: ...\n\n[PLAYER OPTIONS]\n1) ...\n2) ...\n"
        }
        (NodeKind::Choice, Lang::Ru) => {
            "[СОСТОЯНИЕ NPC]\nНастроение, цель и скрытый мотив.\n\n[РЕПЛИКИ]\n— Персонаж: ...\n— Игрок: ...\n\n[ВАРИАНТЫ ОТВЕТА]\n1) ...\n2) ...\n"
        }
        (NodeKind::Choice, Lang::Es) => {
            "[ESTADO DEL NPC]\nEstado de ánimo, objetivo y motivo oculto.\n\n[LÍNEAS]\n— NPC: ...\n— Jugador: ...\n\n[OPCIONES DEL JUGADOR]\n1) ...\n2) ...\n"
        }
        (NodeKind::Lore, Lang::En) => {
            "[SOURCE]\nNote, legend, carving, or rumor.\n\n[CORE MYTH]\nWhat does the player learn about the world?\n\n[CONNECTION]\nHow does it tie into the main story?\n"
        }
        (NodeKind::Lore, Lang::Ru) => {
            "[ИСТОЧНИК]\nЗаписка, легенда, надпись на камне или слух.\n\n[СУТЬ]\nЧто узнаёт игрок о мире?\n\n[СВЯЗЬ С СЮЖЕТОМ]\nНа что это намекает?\n"
        }
        (NodeKind::Lore, Lang::Es) => {
            "[FUENTE]\nNota, leyenda, inscripción en piedra o rumor.\n\n[NÚCLEO DEL MITO]\n¿Qué aprende el jugador sobre el mundo?\n\n[CONEXIÓN]\n¿Cómo se conecta con la historia principal?\n"
        }
        (NodeKind::End, Lang::En) => "[ENDING]\nHow does the story conclude?\n",
        (NodeKind::End, Lang::Ru) => "[ФИНАЛ]\nЧем заканчивается история?\n",
        (NodeKind::End, Lang::Es) => "[FINAL]\n¿Cómo concluye la historia?\n",
    };

    if !content.is_empty() && !content.ends_with('\n') {
        content.push_str("\n\n");
    } else if !content.is_empty() && !content.ends_with("\n\n") {
        content.push('\n');
    }
    content.push_str(tpl);
}

#[cfg(test)]
mod preset_tests {
    use crate::app::{LoreCraftApp, Preset};
    use crate::graph::NodeKind;
    use eframe::egui;

    #[test]
    fn all_starter_presets_validate_with_zero_diagnostics() {
        crate::i18n::_init_maps();
        let mut app = LoreCraftApp::default();
        app.create_preset_project(Preset::Chronicle);
        assert!(app.project.validate().is_empty(), "preset Chronicle must validate without diagnostics");
    }

    #[test]
    fn chronicle_preset_has_comment_state_and_no_dead_end_branches() {
        crate::i18n::_init_maps();
        let mut app = LoreCraftApp::default();
        app.create_preset_project(Preset::Chronicle);
        let project = &app.project;

        assert!(project.nodes.iter().any(|node| node.kind == NodeKind::Comment && !node.content.trim().is_empty()));

        let state = project.nodes.iter().find(|node| node.kind == NodeKind::State).expect("state node");
        assert!(!state.state_changes.is_empty());
        for change in &state.state_changes {
            let character = project.characters.iter().find(|character| character.id == change.character_id).expect("state character");
            assert!(character.vars.iter().any(|var| var.key == change.key), "state change must target a tracked variable on a preset character");
        }

        for node in &project.nodes {
            if node.kind == NodeKind::End || node.kind == NodeKind::Jump || node.kind.is_attached() {
                continue;
            }
            assert!(
                node.outputs.iter().any(|port| port.target.is_some_and(|target| project.node(target).is_some())),
                "non-End branch node {:?} must not be a dead end",
                node.kind
            );
        }
    }

    #[test]
    fn starter_story_has_inky_and_lora_with_tracked_state_changes() {
        for lang in [crate::i18n::Lang::En, crate::i18n::Lang::Ru, crate::i18n::Lang::Es] {
            let mut app = LoreCraftApp { lang, ..Default::default() };
            app.create_preset_project(Preset::Chronicle);
            let project = &app.project;
            assert_eq!(project.characters.len(), 2);
            let state = project.nodes.iter().find(|node| node.kind == NodeKind::State).expect("state node");
            for character in &project.characters {
                assert!(!character.vars.is_empty());
                for var in &character.vars {
                    assert!(
                        state.state_changes.iter().any(|change| change.character_id == character.id && change.key == var.key),
                        "every starter variable should be changed by the State node"
                    );
                }
            }
            let dialogue = project.nodes.iter().find(|node| node.kind == NodeKind::Dialogue).expect("dialogue node");
            assert!(dialogue.dialogue_lines.iter().all(|line| line.speaker_id.is_some()));
        }
    }

    #[test]
    fn starter_story_keeps_spine_compact_beside_quest_and_todo() {
        crate::i18n::_init_maps();
        let mut app = LoreCraftApp { lang: crate::i18n::Lang::En, ..Default::default() };
        app.create_preset_project(Preset::Chronicle);
        let lake_id = app.project.nodes.iter().find(|node| node.kind == NodeKind::Dialogue).expect("Lake Geneva dialogue").id;
        let lake_comment =
            app.project.add_typed_branch(lake_id, NodeKind::Comment, 300.0, "Branch", "Lake Geneva Note").expect("comment attached to Lake Geneva");
        let lake_quest =
            app.project.add_typed_branch(lake_id, NodeKind::Quest, 300.0, "Branch", "Lake Geneva Quest").expect("quest attached to Lake Geneva");
        let heights = app.canvas.layout_heights(&app.project, false);
        crate::layout::auto_layout_filtered(&mut app.project, &heights, &std::collections::HashSet::new(), false, crate::node_ui::layout_metrics());
        let project = &app.project;
        let quest = project.nodes.iter().find(|node| node.kind == NodeKind::Quest && node.title.starts_with("Find the missing")).expect("Quest 1");
        let todo = project.nodes.iter().find(|node| node.kind == NodeKind::Todo).expect("todo");
        let scene = project
            .nodes
            .iter()
            .find(|node| {
                node.kind == NodeKind::Scene
                    && node.outputs.iter().filter_map(|port| port.target).any(|id| id == quest.id)
                    && node.outputs.iter().filter_map(|port| port.target).any(|id| id == todo.id)
            })
            .expect("scene with quest and todo");
        assert!(scene.gameplay_note.is_some(), "starter scene should have a gameplay wing");
        let lake_geneva = project.node(lake_id).expect("Lake Geneva dialogue");
        assert!(lake_geneva.title.starts_with("Lake Geneva, 1816"));
        assert!(project.node(lake_comment).is_some(), "Comment attached to Lake Geneva should survive layout");
        assert!(project.node(lake_quest).is_some(), "Quest attached to Lake Geneva should survive layout");

        let rect = |node: &crate::graph::GraphNode| {
            let width = node.width.clamp(160.0, 720.0).max(if node.kind == NodeKind::Chapter { 320.0 } else { 0.0 });
            let height = heights.get(&node.id).copied().unwrap_or(crate::layout::DEFAULT_CARD_H);
            egui::Rect::from_min_size(egui::pos2(node.pos[0], node.pos[1]), egui::vec2(width, height))
        };
        let quest_rect = rect(quest);
        let scene_width = scene.width.clamp(160.0, 720.0);
        let lake_rect = rect(lake_geneva);

        // Quest 1 starts at globe.x + globe.width + H_GAP (tightly aligned beneath Gameplay).
        assert_eq!(quest_rect.min.x, scene.pos[0] + scene_width + 48.0, "Quest 1 must start at scene.x + scene.width + H_GAP");

        // Lake Geneva sits strictly below Ending 1 / Ending 2 (>= ending_bottom + V_GAP).
        let endings: Vec<_> = [quest, todo]
            .iter()
            .flat_map(|node| node.outputs.iter().filter_map(|port| port.target))
            .filter_map(|id| project.node(id))
            .filter(|node| node.kind == NodeKind::End)
            .collect();
        assert_eq!(endings.len(), 2, "Quest 1 and Todo 1 should each end at an Ending node");
        let ending_bottom = endings.iter().map(|ending| rect(ending).max.y).fold(f32::NEG_INFINITY, f32::max);
        assert!(lake_rect.min.y >= ending_bottom + 64.0, "Lake Geneva must sit at least V_GAP below Ending 1 / Ending 2");

        // Zero pairwise card overlaps across all nodes, including attachments on Lake Geneva.
        let rects: Vec<_> = project.nodes.iter().map(|node| (node.title.as_str(), rect(node))).collect();
        for (index, (name_a, rect_a)) in rects.iter().enumerate() {
            for (name_b, rect_b) in rects.iter().skip(index + 1) {
                assert!(!rect_a.intersects(*rect_b), "{name_a} must not overlap {name_b}: {rect_a:?} vs {rect_b:?}");
            }
        }
    }
}
