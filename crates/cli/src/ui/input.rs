//! A line of text being typed: the filter, a command, a reason or a setting's value.

use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// What a key did to the line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Edited {
    Changed,
    Moved,
    Submit,
    Cancel,
    /// Not a key for the line, such as up and down.
    Ignored,
}

/// Bytes a line holds at most; what a paste brings past that is dropped.
pub(crate) const MAX_LINE: usize = 64 << 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Line {
    pub(crate) text: String,
    /// The cursor as a byte position on a character boundary.
    pub(crate) cursor: usize,
}

impl Line {
    pub(crate) fn new(text: &str) -> Self {
        Self { text: text.to_owned(), cursor: text.len() }
    }

    pub(crate) fn set(&mut self, text: &str) {
        text.clone_into(&mut self.text);
        self.cursor = text.len();
    }

    pub(crate) fn insert(&mut self, text: &str) {
        let mut room = MAX_LINE.saturating_sub(self.text.len());
        let text: String = text
            .chars()
            .filter(|c| !c.is_control())
            .take_while(|c| {
                let fits = c.len_utf8() <= room;
                room = room.saturating_sub(c.len_utf8());
                fits
            })
            .collect();
        self.text.insert_str(self.cursor, &text);
        self.cursor += text.len();
    }

    fn previous(&self) -> usize {
        self.text[..self.cursor].char_indices().next_back().map_or(0, |(i, _)| i)
    }

    fn next(&self) -> usize {
        self.text[self.cursor..].chars().next().map_or(self.cursor, |c| self.cursor + c.len_utf8())
    }

    /// The start of the word before the cursor, for ctrl-w.
    fn word_start(&self) -> usize {
        let before = self.text[..self.cursor].trim_end();
        before.rfind(|c: char| c.is_whitespace() || c == '/').map_or(0, |i| i + 1)
    }

    pub(crate) fn handle(&mut self, key: KeyEvent) -> Edited {
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        match key.code {
            KeyCode::Enter => Edited::Submit,
            KeyCode::Esc => Edited::Cancel,
            KeyCode::Char('c') if ctrl => Edited::Cancel,
            KeyCode::Char('u') if ctrl => {
                self.text.replace_range(..self.cursor, "");
                self.cursor = 0;
                Edited::Changed
            }
            KeyCode::Char('w') if ctrl => {
                let start = self.word_start();
                self.text.replace_range(start..self.cursor, "");
                self.cursor = start;
                Edited::Changed
            }
            KeyCode::Char('a') if ctrl => {
                self.cursor = 0;
                Edited::Moved
            }
            KeyCode::Char('e') if ctrl => {
                self.cursor = self.text.len();
                Edited::Moved
            }
            KeyCode::Char(c) if !ctrl => {
                self.insert(c.encode_utf8(&mut [0; 4]));
                Edited::Changed
            }
            KeyCode::Backspace => {
                if self.cursor == 0 {
                    return Edited::Moved;
                }
                let start = self.previous();
                self.text.replace_range(start..self.cursor, "");
                self.cursor = start;
                Edited::Changed
            }
            KeyCode::Delete => {
                let end = self.next();
                if end == self.cursor {
                    return Edited::Moved;
                }
                self.text.replace_range(self.cursor..end, "");
                Edited::Changed
            }
            KeyCode::Left => {
                self.cursor = self.previous();
                Edited::Moved
            }
            KeyCode::Right => {
                self.cursor = self.next();
                Edited::Moved
            }
            KeyCode::Home => {
                self.cursor = 0;
                Edited::Moved
            }
            KeyCode::End => {
                self.cursor = self.text.len();
                Edited::Moved
            }
            _ => Edited::Ignored,
        }
    }

    /// The display column of the cursor.
    pub(crate) fn cursor_column(&self) -> u16 {
        u16::try_from(ratatui::text::Line::raw(&self.text[..self.cursor]).width()).unwrap_or(u16::MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::{Edited, Line};
    use crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

    fn key(code: KeyCode) -> KeyEvent {
        KeyEvent::new(code, KeyModifiers::NONE)
    }

    #[test]
    fn a_line_holds_at_most_its_limit() {
        let mut line = Line::default();
        for _ in 0..40 {
            line.insert(&"é".repeat(10_000));
        }
        assert!(line.text.len() <= super::MAX_LINE && line.text.len() > super::MAX_LINE - 2);
        assert_eq!(line.cursor, line.text.len());
        line.insert("x");
        assert!(line.text.len() <= super::MAX_LINE);
    }

    #[test]
    fn typing_and_moving() {
        let mut line = Line::default();
        for c in "héllo wörld".chars() {
            assert_eq!(line.handle(key(KeyCode::Char(c))), Edited::Changed);
        }
        line.handle(key(KeyCode::Left));
        line.handle(key(KeyCode::Backspace));
        assert_eq!(line.text, "héllo wörd");
        line.handle(KeyEvent::new(KeyCode::Char('w'), KeyModifiers::CONTROL));
        assert_eq!(line.text, "héllo d");
        line.handle(key(KeyCode::Home));
        line.handle(key(KeyCode::Delete));
        assert_eq!(line.text, "éllo d");
        assert_eq!(line.cursor_column(), 0);
        assert_eq!(line.handle(key(KeyCode::Enter)), Edited::Submit);
        assert_eq!(line.handle(key(KeyCode::Up)), Edited::Ignored);
    }
}
