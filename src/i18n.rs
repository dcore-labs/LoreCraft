use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Ru,
}

pub fn tr(lang: Lang, en: &'static str, ru: &'static str) -> &'static str {
    if lang == Lang::Ru { ru } else { en }
}

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
pub struct Prefs {
    pub lang: Lang,
    pub font: crate::fonts::AppFont,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            lang: Lang::En,
            font: crate::fonts::AppFont::JetBrainsMono,
        }
    }
}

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