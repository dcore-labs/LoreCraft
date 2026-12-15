use serde::{Deserialize, Serialize};
use std::sync::OnceLock;
use std::collections::HashMap;

#[allow(dead_code)]

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Lang {
    #[default]
    En,
    Ru,
}

#[allow(dead_code)]
pub fn tr(lang: Lang, en: &'static str, ru: &'static str) -> &'static str {
    if lang == Lang::Ru { ru } else { en }
}

// Загрузчики JSON-локалей
static EN_MAP: OnceLock<HashMap<String, String>> = OnceLock::new();
static RU_MAP: OnceLock<HashMap<String, String>> = OnceLock::new();

// Инициализация карт локалей
pub fn _init_maps() {
    let en_map = serde_json::from_str(include_str!("../assets/locales/en.json")).unwrap_or_default();
    let ru_map = serde_json::from_str(include_str!("../assets/locales/ru.json")).unwrap_or_default();
    EN_MAP.set(en_map).ok();
    RU_MAP.set(ru_map).ok();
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

// Загрузчики JSON-локалей (используются внутри _init_maps)
const EN_JSON: &str = include_str!("../assets/locales/en.json");
const RU_JSON: &str = include_str!("../assets/locales/ru.json");

// Функции инициализации (теперь вызывается _init_maps, но функции оставлены для возможного использования)
fn init_en_map() -> HashMap<String, String> {
    serde_json::from_str(EN_JSON).unwrap_or_default()
}

fn init_ru_map() -> HashMap<String, String> {
    serde_json::from_str(RU_JSON).unwrap_or_default()
}

pub fn t(lang: Lang, key: &'static str) -> &'static str {
    let map = match lang {
        Lang::En => EN_MAP.get(),
        Lang::Ru => RU_MAP.get(),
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