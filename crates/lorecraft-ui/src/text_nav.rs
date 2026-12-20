//! Shared text navigation and word-boundary helpers for `egui` TextEdit widgets,
//! supporting Unicode (Latin, Cyrillic, mixed punctuation, etc.) safely on char boundaries.

use eframe::egui;

/// Checks if a character is part of a "word" (alphanumeric or underscore).
pub fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Converts a character index to a byte index in a string slice.
pub fn byte_index_for_char(text: &str, char_index: usize) -> usize {
    text.char_indices().nth(char_index).map(|(index, _)| index).unwrap_or(text.len())
}

/// Finds the previous word boundary character index given a text and current character index.
pub fn prev_word_boundary(text: &str, char_idx: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 || char_idx == 0 {
        return 0;
    }
    let mut i = char_idx.min(len);

    // Skip trailing whitespace backwards
    while i > 0 && chars[i - 1].is_whitespace() {
        i -= 1;
    }
    if i == 0 {
        return 0;
    }

    let is_word = is_word_char(chars[i - 1]);
    while i > 0 {
        let prev = chars[i - 1];
        if prev.is_whitespace() {
            break;
        }
        if is_word_char(prev) != is_word {
            break;
        }
        i -= 1;
    }
    i
}

/// Finds the next word boundary character index given a text and current character index.
pub fn next_word_boundary(text: &str, char_idx: usize) -> usize {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    if len == 0 || char_idx >= len {
        return len;
    }
    let mut i = char_idx;

    // Skip leading whitespace forwards
    while i < len && chars[i].is_whitespace() {
        i += 1;
    }
    if i >= len {
        return len;
    }

    let is_word = is_word_char(chars[i]);
    while i < len {
        let c = chars[i];
        if c.is_whitespace() {
            break;
        }
        if is_word_char(c) != is_word {
            break;
        }
        i += 1;
    }
    i
}

/// Deletes the word forward starting at `char_idx`, returning the modified string and the new character index.
pub fn delete_word_forward(text: &str, char_idx: usize) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let start = char_idx.min(len);
    if start >= len {
        return (text.to_string(), len);
    }
    let end = next_word_boundary(text, start);
    let byte_start = byte_index_for_char(text, start);
    let byte_end = byte_index_for_char(text, end);
    let mut new_text = text.to_string();
    new_text.replace_range(byte_start..byte_end, "");
    (new_text, start)
}

/// Deletes the word backward ending at `char_idx`, returning the modified string and the new character index.
pub fn delete_word_backward(text: &str, char_idx: usize) -> (String, usize) {
    let chars: Vec<char> = text.chars().collect();
    let len = chars.len();
    let end = char_idx.min(len);
    if end == 0 {
        return (text.to_string(), 0);
    }
    let start = prev_word_boundary(text, end);
    let byte_start = byte_index_for_char(text, start);
    let byte_end = byte_index_for_char(text, end);
    let mut new_text = text.to_string();
    new_text.replace_range(byte_start..byte_end, "");
    (new_text, start)
}

/// Handles keyboard navigation and word deletion shortcuts (`Ctrl+Delete`, `Ctrl+Backspace`, `Ctrl+Left`, `Ctrl+Right`)
/// for a focused `TextEdit` widget in `egui`.
pub fn handle_text_nav(ui: &egui::Ui, id: egui::Id, text: &mut String) -> bool {
    let ctx = ui.ctx();
    if !ctx.memory(|memory| memory.has_focus(id)) {
        return false;
    }

    let input_state = ctx.input(|i| {
        let ctrl = i.modifiers.ctrl && !i.modifiers.shift && !i.modifiers.alt;
        let delete_pressed = ctrl && i.key_pressed(egui::Key::Delete);
        let backspace_pressed = ctrl && i.key_pressed(egui::Key::Backspace);
        let left_pressed = ctrl && i.key_pressed(egui::Key::ArrowLeft);
        let right_pressed = ctrl && i.key_pressed(egui::Key::ArrowRight);
        (delete_pressed, backspace_pressed, left_pressed, right_pressed)
    });

    if !input_state.0 && !input_state.1 && !input_state.2 && !input_state.3 {
        return false;
    }

    // Consume the corresponding events so egui doesn't double-process them
    ctx.input_mut(|input| {
        input.events.retain(|event| {
            if let egui::Event::Key { key, pressed: true, modifiers, .. } = event {
                if modifiers.ctrl
                    && !modifiers.shift
                    && !modifiers.alt
                    && ((*key == egui::Key::Delete && input_state.0)
                        || (*key == egui::Key::Backspace && input_state.1)
                        || (*key == egui::Key::ArrowLeft && input_state.2)
                        || (*key == egui::Key::ArrowRight && input_state.3))
                {
                    return false;
                }
            }
            true
        });
    });

    let mut state = egui::TextEdit::load_state(ctx, id).unwrap_or_default();
    let char_cursor = state.cursor.char_range().map(|range| range.primary.index).unwrap_or_else(|| text.chars().count());

    let mut new_cursor = char_cursor;
    let mut modified = false;

    if input_state.0 || input_state.1 {
        // Add an undo point before mutating text, so Ctrl+Z can restore the deleted word
        let mut undoer = state.undoer();
        let current_ccursor = state.cursor.char_range().unwrap_or_else(|| egui::text::CCursorRange::one(egui::text::CCursor::new(char_cursor)));
        undoer.add_undo(&(current_ccursor, text.clone()));
        undoer.feed_state(ctx.input(|i| i.time), &(current_ccursor, text.clone()));
        state.set_undoer(undoer);
    }

    if input_state.0 {
        // Ctrl+Delete
        let (new_text, c) = delete_word_forward(text, char_cursor);
        *text = new_text;
        new_cursor = c;
        modified = true;
    } else if input_state.1 {
        // Ctrl+Backspace
        let (new_text, c) = delete_word_backward(text, char_cursor);
        *text = new_text;
        new_cursor = c;
        modified = true;
    } else if input_state.2 {
        // Ctrl+Left
        new_cursor = prev_word_boundary(text, char_cursor);
    } else if input_state.3 {
        // Ctrl+Right
        new_cursor = next_word_boundary(text, char_cursor);
    }

    state.cursor.set_char_range(Some(egui::text::CCursorRange::one(egui::text::CCursor::new(new_cursor))));
    state.store(ctx, id);

    modified
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_empty_string() {
        assert_eq!(prev_word_boundary("", 0), 0);
        assert_eq!(next_word_boundary("", 0), 0);
        assert_eq!(delete_word_forward("", 0), ("".to_string(), 0));
        assert_eq!(delete_word_backward("", 0), ("".to_string(), 0));
    }

    #[test]
    fn test_latin_words() {
        let s = "hello world test";
        // "hello" ends at index 5
        assert_eq!(next_word_boundary(s, 0), 5);
        assert_eq!(next_word_boundary(s, 5), 11); // " world" -> 'w' is at 6, word ends at 11
        assert_eq!(prev_word_boundary(s, 11), 6);
        assert_eq!(prev_word_boundary(s, 5), 0);

        let (res, c) = delete_word_forward("hello world", 0);
        assert_eq!(res, " world");
        assert_eq!(c, 0);

        let (res, c) = delete_word_backward("hello world", 11);
        assert_eq!(res, "hello ");
        assert_eq!(c, 6);
    }

    #[test]
    fn test_cyrillic_words() {
        let s = "привет мир тест";
        let count = s.chars().count();
        assert_eq!(count, 15);
        // "привет" has 6 chars
        assert_eq!(next_word_boundary(s, 0), 6);
        // "мир" starts at index 7
        assert_eq!(next_word_boundary(s, 6), 10);
        assert_eq!(prev_word_boundary(s, 10), 7);
        assert_eq!(prev_word_boundary(s, 6), 0);

        let (res, c) = delete_word_forward("привет мир", 0);
        assert_eq!(res, " мир");
        assert_eq!(c, 0);

        let (res, c) = delete_word_backward("привет мир", 10);
        assert_eq!(res, "привет ");
        assert_eq!(c, 7);
    }

    #[test]
    fn test_punctuation_and_spaces() {
        let s = "hello,   world!";
        // comma is punctuation
        assert_eq!(next_word_boundary(s, 0), 5); // after hello
        assert_eq!(next_word_boundary(s, 5), 6); // comma
        assert_eq!(next_word_boundary(s, 6), 14); // skips spaces, ends after world
        assert_eq!(next_word_boundary(s, 14), 15); // exclamation mark

        // Start/end boundaries
        assert_eq!(prev_word_boundary(s, 0), 0);
        assert_eq!(next_word_boundary(s, s.chars().count()), s.chars().count());

        // Punctuation run backward delete
        let (res, c) = delete_word_forward("Wow!!! Nice", 3);
        assert_eq!(res, "Wow Nice");
        assert_eq!(c, 3);
    }
}
