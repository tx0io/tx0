//! A line of text input with a cursor and the usual editing keys.

use crate::buffer::Buffer;
use crate::input::{Key, KeyCode, Mods};
use crate::layout::Rect;
use crate::style::Style;
use crate::width::{graphemes, str_width};

/// The text being typed and the cursor in it, as a byte offset at a cluster boundary.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct InputLine {
    pub text: String,
    pub cursor: usize,
}

/// What a key did to an input line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputAction {
    /// The key means nothing here.
    Ignored,
    /// The cursor moved; the text is the same.
    Moved,
    Changed,
    Submit,
    Cancel,
}

impl InputLine {
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self { text: text.to_owned(), cursor: text.len() }
    }

    fn previous_boundary(&self) -> usize {
        let mut last = 0;
        for i in self.boundaries() {
            if i >= self.cursor {
                break;
            }
            last = i;
        }
        last
    }

    fn next_boundary(&self) -> usize {
        self.boundaries().find(|&i| i > self.cursor).unwrap_or(self.text.len())
    }

    /// The start of every cluster and the end of the text.
    fn boundaries(&self) -> impl Iterator<Item = usize> + '_ {
        let mut at = 0;
        graphemes(&self.text)
            .map(move |(c, _)| {
                let start = at;
                at += c.len();
                start
            })
            .chain(std::iter::once(self.text.len()))
    }

    /// The start of the word before the cursor, for Ctrl-W.
    fn word_start(&self) -> usize {
        let before = &self.text[..self.cursor];
        let trimmed = before.trim_end();
        trimmed.rfind(char::is_whitespace).map_or(0, |i| i + 1)
    }

    /// Inserts text at the cursor; line breaks become spaces.
    pub fn insert(&mut self, text: &str) {
        let clean: String = text.chars().map(|c| if c.is_control() { ' ' } else { c }).collect();
        self.text.insert_str(self.cursor, &clean);
        self.cursor += clean.len();
    }

    /// Applies a key.
    pub fn handle(&mut self, key: Key) -> InputAction {
        let ctrl = key.mods.contains(Mods::CTRL);
        match key.code {
            KeyCode::Enter => InputAction::Submit,
            KeyCode::Esc => InputAction::Cancel,
            KeyCode::Char('c' | 'g') if ctrl => InputAction::Cancel,
            KeyCode::Char('a') if ctrl => self.move_to(0),
            KeyCode::Char('e') if ctrl => self.move_to(self.text.len()),
            KeyCode::Char('b') if ctrl => self.move_to(self.previous_boundary()),
            KeyCode::Char('f') if ctrl => self.move_to(self.next_boundary()),
            KeyCode::Char('u') if ctrl => {
                self.text.drain(..self.cursor);
                self.cursor = 0;
                InputAction::Changed
            }
            KeyCode::Char('k') if ctrl => {
                self.text.truncate(self.cursor);
                InputAction::Changed
            }
            KeyCode::Char('w') if ctrl => {
                let start = self.word_start();
                self.text.drain(start..self.cursor);
                self.cursor = start;
                InputAction::Changed
            }
            KeyCode::Char(c) if !ctrl && !key.mods.contains(Mods::ALT) => {
                self.insert(c.encode_utf8(&mut [0; 4]));
                InputAction::Changed
            }
            KeyCode::Backspace if self.cursor > 0 => {
                let start = self.previous_boundary();
                self.text.drain(start..self.cursor);
                self.cursor = start;
                InputAction::Changed
            }
            KeyCode::Delete if self.cursor < self.text.len() => {
                let end = self.next_boundary();
                self.text.drain(self.cursor..end);
                InputAction::Changed
            }
            KeyCode::Left => self.move_to(self.previous_boundary()),
            KeyCode::Right => self.move_to(self.next_boundary()),
            KeyCode::Home => self.move_to(0),
            KeyCode::End => self.move_to(self.text.len()),
            _ => InputAction::Ignored,
        }
    }

    fn move_to(&mut self, at: usize) -> InputAction {
        self.cursor = at;
        InputAction::Moved
    }

    /// Draws `prompt` and the text in one row and returns where the cursor goes. Long text
    /// scrolls so the cursor stays visible.
    pub fn render(
        &self,
        buffer: &mut Buffer,
        area: Rect,
        prompt: &str,
        prompt_style: Style,
        style: Style,
    ) -> (u16, u16) {
        buffer.fill(area.row(0), style);
        let after_prompt = buffer.set_str(area.x, area.y, prompt, prompt_style, area.width);
        let room = usize::from(area.right().saturating_sub(after_prompt)).saturating_sub(1);
        let before = str_width(&self.text[..self.cursor]);
        // Skip whole clusters at the start until the cursor fits.
        let mut skip_bytes = 0;
        let mut skipped = 0;
        for (cluster, width) in graphemes(&self.text) {
            if before - skipped <= room {
                break;
            }
            skipped += usize::from(width);
            skip_bytes += cluster.len();
        }
        buffer.set_str(after_prompt, area.y, &self.text[skip_bytes..], style, room as u16 + 1);
        (after_prompt + (before - skipped) as u16, area.y)
    }
}

#[cfg(test)]
mod tests {
    use super::{InputAction, InputLine};
    use crate::buffer::Buffer;
    use crate::input::{Key, KeyCode, Mods};
    use crate::style::Style;

    fn press(line: &mut InputLine, keys: &[Key]) {
        for key in keys {
            line.handle(*key);
        }
    }

    #[test]
    fn editing_keys() {
        let mut line = InputLine::default();
        let chars: Vec<Key> = "héllo wörld".chars().map(|c| Key::plain(KeyCode::Char(c))).collect();
        press(&mut line, &chars);
        assert_eq!(line.text, "héllo wörld");
        line.handle(Key::new(KeyCode::Char('w'), Mods::CTRL));
        assert_eq!(line.text, "héllo ");
        press(
            &mut line,
            &[Key::plain(KeyCode::Left), Key::plain(KeyCode::Left), Key::plain(KeyCode::Backspace)],
        );
        assert_eq!((line.text.as_str(), line.cursor), ("hélo ", 4));
        assert_eq!(line.handle(Key::plain(KeyCode::Delete)), InputAction::Changed);
        assert_eq!(line.text, "hél ");
        assert_eq!(line.handle(Key::plain(KeyCode::Enter)), InputAction::Submit);
        assert_eq!(line.handle(Key::plain(KeyCode::Esc)), InputAction::Cancel);
        line.handle(Key::new(KeyCode::Char('u'), Mods::CTRL));
        assert_eq!(line.text, " ");
        line.insert("a\nb");
        assert_eq!(line.text, "a b ");
    }

    #[test]
    fn long_text_scrolls_to_the_cursor() {
        let mut buffer = Buffer::new(12, 1);
        let area = buffer.area();
        let line = InputLine::new("abcdefghijklmnop");
        let cursor = line.render(&mut buffer, area, "/ ", Style::DEFAULT, Style::DEFAULT);
        assert_eq!(buffer.to_text(), "/ hijklmnop\n");
        assert_eq!(cursor, (11, 0));
    }

    #[test]
    fn the_cursor_stays_on_cluster_boundaries() {
        tx0_testkit::check("input line cursor stays on boundaries", 1000, |g| {
            let mut line = InputLine::default();
            for _ in 0..g.int_in(0..=30u32) {
                let key = match g.below(6) {
                    0 => Key::plain(KeyCode::Left),
                    1 => Key::plain(KeyCode::Right),
                    2 => Key::plain(KeyCode::Backspace),
                    3 => Key::plain(KeyCode::Delete),
                    4 => Key::new(KeyCode::Char('w'), Mods::CTRL),
                    _ => Key::plain(KeyCode::Char(*g.pick(&['a', ' ', 'é', '\u{301}', '中', '😀']))),
                };
                line.handle(key);
                assert!(line.text.is_char_boundary(line.cursor) && line.cursor <= line.text.len());
            }
        });
    }
}
