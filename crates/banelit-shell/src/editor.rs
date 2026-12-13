#[cfg(target_os = "macos")]
use std::process::{Command, Stdio};

/// Text editing state for `<input>` and `<textarea>` with caret, selection, and undo/redo.
#[derive(Debug, Clone, Default)]
pub struct TextEditor {
    pub text: String,
    /// Caret position in char indices.
    pub caret: usize,
    /// Selection anchor in char indices.
    pub anchor: Option<usize>,
    undo_stack: Vec<(String, usize)>,
    redo_stack: Vec<(String, usize)>,
}

impl TextEditor {
    pub fn new(initial: impl Into<String>) -> Self {
        let text = initial.into();
        let caret = text.chars().count();
        Self {
            text,
            caret,
            anchor: None,
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
        }
    }

    pub fn set_text(&mut self, s: &str) {
        if self.text != s {
            self.text = s.to_string();
            self.caret = self.caret.min(self.text.chars().count());
            self.anchor = None;
        }
    }

    fn char_len(&self) -> usize {
        self.text.chars().count()
    }

    fn byte_idx(&self, char_idx: usize) -> usize {
        self.text
            .char_indices()
            .nth(char_idx)
            .map(|(i, _)| i)
            .unwrap_or(self.text.len())
    }

    fn push_undo(&mut self) {
        self.undo_stack.push((self.text.clone(), self.caret));
        if self.undo_stack.len() > 128 {
            self.undo_stack.remove(0);
        }
        self.redo_stack.clear();
    }

    pub fn selection_range(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        if a == self.caret {
            None
        } else if a < self.caret {
            Some((a, self.caret))
        } else {
            Some((self.caret, a))
        }
    }

    pub fn selected_text(&self) -> Option<String> {
        let (start, end) = self.selection_range()?;
        let b0 = self.byte_idx(start);
        let b1 = self.byte_idx(end);
        Some(self.text[b0..b1].to_string())
    }

    fn delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.selection_range() else {
            return false;
        };
        let b0 = self.byte_idx(start);
        let b1 = self.byte_idx(end);
        self.text.replace_range(b0..b1, "");
        self.caret = start;
        self.anchor = None;
        true
    }

    pub fn insert_str(&mut self, s: &str) {
        self.push_undo();
        self.delete_selection();
        let b = self.byte_idx(self.caret);
        self.text.insert_str(b, s);
        self.caret += s.chars().count();
        self.anchor = None;
    }

    pub fn backspace(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection();
            return;
        }
        if self.caret > 0 {
            self.push_undo();
            let b0 = self.byte_idx(self.caret - 1);
            let b1 = self.byte_idx(self.caret);
            self.text.replace_range(b0..b1, "");
            self.caret -= 1;
        }
    }

    pub fn delete(&mut self) {
        if self.selection_range().is_some() {
            self.push_undo();
            self.delete_selection();
            return;
        }
        if self.caret < self.char_len() {
            self.push_undo();
            let b0 = self.byte_idx(self.caret);
            let b1 = self.byte_idx(self.caret + 1);
            self.text.replace_range(b0..b1, "");
        }
    }

    pub fn move_left(&mut self, select: bool) {
        if select && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        } else if !select {
            self.anchor = None;
        }
        self.caret = self.caret.saturating_sub(1);
    }

    pub fn move_right(&mut self, select: bool) {
        if select && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        } else if !select {
            self.anchor = None;
        }
        self.caret = (self.caret + 1).min(self.char_len());
    }

    pub fn home(&mut self, select: bool) {
        if select && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        } else if !select {
            self.anchor = None;
        }
        self.caret = 0;
    }

    pub fn end(&mut self, select: bool) {
        if select && self.anchor.is_none() {
            self.anchor = Some(self.caret);
        } else if !select {
            self.anchor = None;
        }
        self.caret = self.char_len();
    }

    pub fn select_all(&mut self) {
        self.anchor = Some(0);
        self.caret = self.char_len();
    }

    pub fn undo(&mut self) -> bool {
        if let Some((prev_text, prev_caret)) = self.undo_stack.pop() {
            self.redo_stack.push((self.text.clone(), self.caret));
            self.text = prev_text;
            self.caret = prev_caret;
            self.anchor = None;
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some((next_text, next_caret)) = self.redo_stack.pop() {
            self.undo_stack.push((self.text.clone(), self.caret));
            self.text = next_text;
            self.caret = next_caret;
            self.anchor = None;
            true
        } else {
            false
        }
    }
}

pub fn system_clipboard_set(text: &str, fallback: &mut String) {
    *fallback = text.to_string();
    #[cfg(target_os = "macos")]
    {
        if let Ok(mut child) = Command::new("pbcopy").stdin(Stdio::piped()).spawn() {
            if let Some(mut stdin) = child.stdin.take() {
                use std::io::Write;
                let _ = stdin.write_all(text.as_bytes());
            }
            let _ = child.wait();
        }
    }
}

pub fn system_clipboard_get(fallback: &str) -> String {
    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("pbpaste").output()
            && out.status.success()
            && let Ok(s) = String::from_utf8(out.stdout)
        {
            return s;
        }
    }
    fallback.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn editor_caret_selection_and_undo() {
        let mut ed = TextEditor::new("hello");
        ed.insert_str(" world");
        assert_eq!(ed.text, "hello world");
        ed.move_left(true);
        ed.move_left(true);
        assert_eq!(ed.selected_text().as_deref(), Some("ld"));
        ed.backspace();
        assert_eq!(ed.text, "hello wor");
        assert!(ed.undo());
        assert_eq!(ed.text, "hello world");
        assert!(ed.redo());
        assert_eq!(ed.text, "hello wor");
    }
}
