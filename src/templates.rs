use crate::graph::NodeKind;
use crate::i18n::Lang;

pub fn insert_skeleton_for(kind: NodeKind, content: &mut String, lang: Lang) {
    let tpl = match (kind, lang) {
        (NodeKind::TitlePage | NodeKind::Todo | NodeKind::State | NodeKind::Chapter, _) => "",
        (NodeKind::Scene, Lang::En) => {
            "[LOCATION & MOOD]\nWhere does the scene happen, and what does the player feel?\n\n[EVENT]\nWhat happens here?\n\n[HOOKS]\nWhere does this lead next?\n"
        }
        (NodeKind::Scene, Lang::Ru) => {
            "[ЛОКАЦИЯ И АТМОСФЕРА]\nГде происходит сцена и что чувствует игрок?\n\n[СОБЫТИЕ]\nЧто здесь случается?\n\n[ЗАЦЕПКИ]\nКуда ведёт сцена дальше?\n"
        }
        (NodeKind::Quest, Lang::En) => {
            "[HOOK]\nWho gives the quest and what is the problem?\n\n[OBJECTIVE]\nWhat must the player do?\n\n[CHOICES]\nWhat paths or twists are possible?\n\n[REWARD / OUTCOME]\nHow does it end?\n"
        }
        (NodeKind::Quest, Lang::Ru) => {
            "[ЗАВЯЗКА]\nКто даёт квест и в чём проблема?\n\n[ЦЕЛЬ ИГРОКА]\nЧто нужно сделать?\n\n[ВЫБОР И РАЗВИЛКИ]\nКакие есть пути решения?\n\n[НАГРАДА / ИСХОД]\nЧем всё заканчивается?\n"
        }
        (NodeKind::Dialogue, Lang::En) => {
            "[NPC STATE]\nMood, goal, and hidden motive.\n\n[LINES]\n- NPC: ...\n- Player: ...\n\n[PLAYER OPTIONS]\n1) ...\n2) ...\n"
        }
        (NodeKind::Dialogue, Lang::Ru) => {
            "[СОСТОЯНИЕ NPC]\nНастроение, цель и скрытый мотив.\n\n[РЕПЛИКИ]\n— Персонаж: ...\n— Игрок: ...\n\n[ВАРИАНТЫ ОТВЕТА]\n1) ...\n2) ...\n"
        }
        (NodeKind::Lore, Lang::En) => {
            "[SOURCE]\nNote, legend, carving, or rumor.\n\n[CORE MYTH]\nWhat does the player learn about the world?\n\n[CONNECTION]\nHow does it tie into the main story?\n"
        }
        (NodeKind::Lore, Lang::Ru) => {
            "[ИСТОЧНИК]\nЗаписка, легенда, надпись на камне или слух.\n\n[СУТЬ]\nЧто узнаёт игрок о мире?\n\n[СВЯЗЬ С СЮЖЕТОМ]\nНа что это намекает?\n"
        }
        (NodeKind::End, Lang::En) => "[ENDING]\nHow does the story conclude?\n",
        (NodeKind::End, Lang::Ru) => "[ФИНАЛ]\nЧем заканчивается история?\n",
    };

    if !content.is_empty() && !content.ends_with('\n') {
        content.push_str("\n\n");
    } else if !content.is_empty() && !content.ends_with("\n\n") {
        content.push('\n');
    }
    content.push_str(tpl);
}
