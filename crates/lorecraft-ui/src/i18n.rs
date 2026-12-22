use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::OnceLock;

pub const GITHUB_URL: &str = "https://github.com/dcore-labs/LoreCraft";

#[allow(dead_code)]
#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Ru,
    Es,
}

// Загрузчики JSON-локалей
static EN_MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
static RU_MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
static ES_MAP: OnceLock<HashMap<String, String>> = OnceLock::new();

// Инициализация карт локалей
pub fn _init_maps() {
    let en_map = serde_json::from_str(include_str!("../../../assets/locales/en.json")).unwrap_or_default();
    let ru_map = serde_json::from_str(include_str!("../../../assets/locales/ru.json")).unwrap_or_default();
    let es_map = serde_json::from_str(include_str!("../../../assets/locales/es.json")).unwrap_or_default();
    EN_MAP.set(en_map).ok();
    RU_MAP.set(ru_map).ok();
    ES_MAP.set(es_map).ok();
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(default)]
pub struct Prefs {
    pub lang: Lang,
    pub font: crate::fonts::AppFont,
    pub theme: crate::theme::ThemeMode,
    pub edge_style: crate::canvas_draw::EdgeStyle,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            font: crate::fonts::AppFont::JetBrainsMono,
            theme: crate::theme::ThemeMode::Dark,
            edge_style: crate::canvas_draw::EdgeStyle::Curved,
        }
    }
}

pub fn t(lang: Lang, key: &'static str) -> &'static str {
    let map = match lang {
        Lang::En => EN_MAP.get(),
        Lang::Ru => RU_MAP.get(),
        Lang::Es => ES_MAP.get(),
    };

    let value = map.and_then(|m| m.get(key).map(|s| s.as_str()));
    value.unwrap_or(key)
}

// Вызов инициализации карт при старте (для прототипа вызываем вручную в main)

pub fn load_prefs() -> Prefs {
    // prefs хранятся рядом с проектом или в профиле приложения;
    // для прототипа читаем/пишем в текущей директории.
    let path = "lorecraft_prefs.json";
    if let Ok(data) = std::fs::read_to_string(path) {
        serde_json::from_str(&data).unwrap_or_default()
    } else {
        Prefs::default()
    }
}

pub fn save_prefs(prefs: &Prefs) {
    let path = "lorecraft_prefs.json";
    if let Ok(json) = serde_json::to_string_pretty(prefs) {
        std::fs::write(path, json).ok();
    }
}

pub fn node_label(kind: lorecraft_core::graph::NodeKind, lang: Lang) -> &'static str {
    use lorecraft_core::graph::NodeKind;
    let key = match kind {
        NodeKind::TitlePage => "node_kind.title_page",
        NodeKind::Scene => "node_kind.scene",
        NodeKind::Quest => "node_kind.quest",
        NodeKind::Choice => "node_kind.choice",
        NodeKind::Option => "node_kind.option",
        NodeKind::Todo => "node_kind.todo",
        NodeKind::Lore => "node_kind.lore",
        NodeKind::End => "node_kind.end",
        NodeKind::State => "node_kind.state",
        NodeKind::Chapter => "node_kind.chapter",
        NodeKind::Dialogue => "node_kind.dialogue",
        NodeKind::Jump => "node_kind.jump",
        NodeKind::Comment => "node_kind.comment",
        NodeKind::Material => "node_kind.material",
        NodeKind::Drawing => "node_kind.drawing",
    };
    t(lang, key)
}

#[cfg(test)]
mod tests {
    use super::Prefs;
    use crate::theme::ThemeMode;
    use std::collections::HashSet;

    #[test]
    fn older_preferences_default_to_dark_and_paper_round_trips() {
        let mut prefs: Prefs = serde_json::from_str(r#"{"lang":"En","font":"JetBrainsMono"}"#).unwrap();
        assert_eq!(prefs.theme, ThemeMode::Dark);
        assert_eq!(prefs.edge_style, crate::canvas_draw::EdgeStyle::Curved);
        prefs.theme = ThemeMode::Paper;
        prefs.edge_style = crate::canvas_draw::EdgeStyle::Orthogonal;
        let json = serde_json::to_string(&prefs).unwrap();
        assert!(matches!(
            serde_json::from_str::<Prefs>(&json),
            Ok(value) if value.theme == ThemeMode::Paper && value.edge_style == crate::canvas_draw::EdgeStyle::Orthogonal
        ));
    }

    #[test]
    fn locale_files_have_matching_keys_and_valid_json() {
        let en: serde_json::Value = serde_json::from_str(include_str!("../../../assets/locales/en.json")).expect("en.json must be valid JSON");
        let ru: serde_json::Value = serde_json::from_str(include_str!("../../../assets/locales/ru.json")).expect("ru.json must be valid JSON");
        let en_keys: HashSet<_> = en.as_object().expect("en.json must be an object").keys().collect();
        let es: serde_json::Value = serde_json::from_str(include_str!("../../../assets/locales/es.json")).expect("es.json must be valid JSON");
        let ru_keys: HashSet<_> = ru.as_object().expect("ru.json must be an object").keys().collect();
        let es_keys: HashSet<_> = es.as_object().expect("es.json must be an object").keys().collect();
        assert_eq!(en_keys, ru_keys, "locale files must contain identical keys");
        assert_eq!(en_keys, es_keys, "es.json must contain the exact same keys as en.json");
    }
}
