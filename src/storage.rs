use crate::app::NoteCard;
use std::fs;
use std::path::PathBuf;

const NOTES_DIR: &str = "lorecraft_notes";
pub const SUPPORTED_EXTS: [&str; 3] = ["md", "txt", "fountain"];

pub fn ensure_dir() -> PathBuf {
    let dir = PathBuf::from(NOTES_DIR);
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn sanitize_filename(title: &str) -> String {
    let cleaned: String = title
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_matches('.');
    if trimmed.is_empty() {
        "untitled".to_string()
    } else {
        trimmed.to_string()
    }
}

pub fn load_cards() -> Vec<NoteCard> {
    let dir = ensure_dir();
    let mut cards = Vec::new();

    if let Ok(entries) = fs::read_dir(&dir) {
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|e| e.ok().map(|entry| entry.path()))
            .filter(|p| p.is_file())
            .filter(|p| {
                p.extension()
                    .and_then(|e| e.to_str())
                    .map(|e| SUPPORTED_EXTS.contains(&e.to_lowercase().as_str()))
                    .unwrap_or(false)
            })
            .collect();

        paths.sort();

        for path in paths {
            if let Ok(content) = fs::read_to_string(&path) {
                let title = path
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Без названия")
                    .to_string();
                let ext = path
                    .extension()
                    .and_then(|s| s.to_str())
                    .unwrap_or("md")
                    .to_lowercase();
                let filename = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("note.md")
                    .to_string();
                cards.push(NoteCard {
                    title,
                    content,
                    ext,
                    filename,
                });
            }
        }
    }

    if cards.is_empty() {
        let mut starter = vec![
            NoteCard::new("Сцена 1: Причал", "md"),
            NoteCard::new("Заметка: Атмосфера", "md"),
        ];
        for card in &mut starter {
            let _ = save_card(card);
        }
        return starter;
    }

    cards
}

pub fn save_card(card: &mut NoteCard) -> Result<(), String> {
    let dir = ensure_dir();
    let new_filename = format!("{}.{}", sanitize_filename(&card.title), card.ext);
    let old_path = dir.join(&card.filename);
    let new_path = dir.join(&new_filename);

    if old_path != new_path && old_path.exists() {
        let _ = fs::remove_file(&old_path);
    }

    fs::write(&new_path, &card.content).map_err(|e| format!("Ошибка сохранения: {}", e))?;
    card.filename = new_filename;
    Ok(())
}
