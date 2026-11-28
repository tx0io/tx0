//! The checklist of `tx0 setup` on a terminal: move with the arrows or `j` and `k`, toggle
//! with space, apply with Enter, leave with `q` or Esc.

use std::fmt::Write as _;
use std::io::Write;
use std::time::Duration;

use tx0_sys::term::Terminal;
use tx0_tui::{Event, Key, KeyCode, Parser};

/// One row: the line shown, and the lines below it (the files it writes).
#[derive(Clone, Debug)]
pub(crate) struct Row {
    pub(crate) title: String,
    pub(crate) detail: Vec<String>,
}

#[derive(Debug)]
pub(crate) struct Picker {
    rows: Vec<Row>,
    pub(crate) chosen: Vec<bool>,
    cursor: usize,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    Continue,
    Apply,
    Quit,
}

impl Picker {
    pub(crate) fn new(rows: Vec<Row>) -> Self {
        let chosen = vec![true; rows.len()];
        Self { rows, chosen, cursor: 0 }
    }

    pub(crate) fn key(&mut self, key: Key) -> Step {
        let last = self.rows.len().saturating_sub(1);
        match key.code {
            KeyCode::Up | KeyCode::Char('k') => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Down | KeyCode::Tab | KeyCode::Char('j') => self.cursor = (self.cursor + 1).min(last),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = last,
            KeyCode::Enter => return Step::Apply,
            KeyCode::Esc | KeyCode::Char('q') => return Step::Quit,
            KeyCode::Char('c') if key.is_ctrl('c') => return Step::Quit,
            KeyCode::Char(' ' | 'x') => {
                if let Some(c) = self.chosen.get_mut(self.cursor) {
                    *c = !*c;
                }
            }
            KeyCode::Char('a') => {
                let all = self.chosen.iter().all(|c| *c);
                self.chosen.iter_mut().for_each(|c| *c = !all);
            }
            _ => {}
        }
        Step::Continue
    }

    /// The checklist, one line per entry of the result.
    pub(crate) fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        for (i, row) in self.rows.iter().enumerate() {
            let pointer = if i == self.cursor { '>' } else { ' ' };
            let mark = if self.chosen[i] { 'x' } else { ' ' };
            lines.push(format!("{pointer} [{mark}] {}", row.title));
            for detail in &row.detail {
                lines.push(format!("        {detail}"));
            }
        }
        lines.push(String::new());
        lines.push("  space toggles, a toggles all, enter applies, q quits".to_owned());
        lines
    }
}

/// Lets the user pick on the terminal. Returns `None` when they quit.
pub(crate) fn pick(rows: Vec<Row>, out: &mut dyn Write) -> std::io::Result<Option<Vec<bool>>> {
    let mut picker = Picker::new(rows);
    let mut terminal = Terminal::open()?;
    terminal.enable_raw()?;
    let mut parser = Parser::new();
    let mut shown = 0;
    let mut events = Vec::new();
    let mut buffer = [0u8; 256];
    let result = loop {
        let lines = picker.lines();
        let mut frame = String::new();
        if shown > 0 {
            // Back to the first line of the last frame, which is then cleared.
            let _ = write!(frame, "\x1b[{shown}F\x1b[J");
        }
        for line in &lines {
            frame.push_str(line);
            frame.push_str("\r\n");
        }
        shown = lines.len();
        out.write_all(frame.as_bytes())?;
        out.flush()?;
        terminal.wait(None)?;
        let n = terminal.read(&mut buffer)?;
        if n == 0 {
            break None;
        }
        parser.feed(&buffer[..n], &mut events);
        if parser.has_pending() && !terminal.wait(Some(Duration::from_millis(30)))?.any() {
            // A lone Esc: nothing followed it.
            parser.flush(&mut events);
        }
        let mut step = Step::Continue;
        for event in events.drain(..) {
            if let Event::Key(key) = event {
                step = picker.key(key);
                if step != Step::Continue {
                    break;
                }
            }
        }
        match step {
            Step::Continue => {}
            Step::Apply => break Some(picker.chosen.clone()),
            Step::Quit => break None,
        }
    };
    terminal.restore()?;
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::{Picker, Row, Step};
    use tx0_tui::{Key, KeyCode, Mods};

    fn key(code: KeyCode) -> Key {
        Key::plain(code)
    }

    #[test]
    fn keys_move_and_toggle() {
        let row = |t: &str| Row { title: t.to_owned(), detail: vec![format!("{t}.json")] };
        let mut picker = Picker::new(vec![row("a"), row("b"), row("c")]);
        assert_eq!(picker.lines()[0], "> [x] a");
        assert_eq!(picker.lines()[1], "        a.json");
        assert_eq!(picker.key(key(KeyCode::Char('j'))), Step::Continue);
        picker.key(key(KeyCode::Char(' ')));
        assert_eq!(picker.chosen, [true, false, true]);
        assert_eq!(picker.lines()[2], "> [ ] b");
        picker.key(key(KeyCode::Down));
        picker.key(key(KeyCode::Down));
        picker.key(key(KeyCode::Char(' ')));
        assert_eq!(picker.chosen, [true, false, false], "the cursor stops at the last row");
        picker.key(key(KeyCode::Char('a')));
        assert_eq!(picker.chosen, [true, true, true]);
        picker.key(key(KeyCode::Char('a')));
        assert_eq!(picker.chosen, [false, false, false]);
        assert_eq!(picker.key(key(KeyCode::Enter)), Step::Apply);
        assert_eq!(picker.key(key(KeyCode::Char('q'))), Step::Quit);
        assert_eq!(picker.key(Key::new(KeyCode::Char('c'), Mods::CTRL)), Step::Quit);
    }
}
