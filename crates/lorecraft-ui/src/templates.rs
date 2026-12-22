use crate::graph::NodeKind;
use crate::i18n::Lang;

pub fn glass_harbor_icons() -> (Vec<u32>, Vec<u32>) {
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

    #[test]
    fn all_starter_presets_validate_with_zero_diagnostics() {
        for preset in [Preset::Chronicle] {
            let mut app = LoreCraftApp::default();
            app.create_preset_project(preset);
            let preset_name = match preset {
                Preset::Chronicle => "Chronicle",
            };
            assert!(app.project.validate().is_empty(), "preset {preset_name} must validate without diagnostics");
        }
    }

    #[test]
    fn chronicle_preset_has_comment_state_and_no_dead_end_branches() {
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
}
