//! A small terminal emulator, for tests: it interprets output the way a terminal does and
//! keeps the resulting screen.
//!
//! It knows what full-screen programs use: text with wide characters and combining marks,
//! cursor movement, erasing, attributes and colors, the alternate screen and the cursor's
//! visibility. Other sequences are read and ignored.

use crate::buffer::Buffer;
use crate::style::{Attrs, Color, Style};
use crate::width::{char_width, is_pictographic, is_regional_indicator, is_skin_tone, str_width};

#[derive(Clone, Debug, PartialEq, Eq)]
struct Slot {
    text: String,
    width: u8,
    style: Style,
}

impl Slot {
    fn blank(style: Style) -> Self {
        Self { text: " ".into(), width: 1, style: Style { fg: Color::Reset, attrs: Attrs::NONE, ..style } }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum State {
    Ground,
    Escape,
    Csi,
    Osc,
    OscEscape,
    /// A sequence with one more byte to skip, such as `ESC ( B`.
    SkipOne,
}

/// The screen of an emulated terminal.
#[derive(Clone, Debug)]
pub struct Screen {
    width: u16,
    height: u16,
    slots: Vec<Slot>,
    x: u16,
    y: u16,
    /// The cursor is past the last column; the next character goes to the next line.
    wrap_pending: bool,
    pen: Style,
    cursor_visible: bool,
    alternate: bool,
    state: State,
    params: Vec<u8>,
    utf8: Vec<u8>,
}

impl Screen {
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self {
            width,
            height,
            slots: vec![Slot::blank(Style::DEFAULT); usize::from(width) * usize::from(height)],
            x: 0,
            y: 0,
            wrap_pending: false,
            pen: Style::DEFAULT,
            cursor_visible: true,
            alternate: false,
            state: State::Ground,
            params: Vec::new(),
            utf8: Vec::new(),
        }
    }

    /// Changes the size, keeping what fits.
    pub fn resize(&mut self, width: u16, height: u16) {
        let mut slots = vec![Slot::blank(Style::DEFAULT); usize::from(width) * usize::from(height)];
        for y in 0..height.min(self.height) {
            for x in 0..width.min(self.width) {
                slots[usize::from(y) * usize::from(width) + usize::from(x)] = self.slot(x, y).clone();
            }
        }
        self.slots = slots;
        self.width = width;
        self.height = height;
        self.x = self.x.min(width.saturating_sub(1));
        self.y = self.y.min(height.saturating_sub(1));
    }

    fn slot(&self, x: u16, y: u16) -> &Slot {
        &self.slots[usize::from(y) * usize::from(self.width) + usize::from(x)]
    }

    fn slot_mut(&mut self, x: u16, y: u16) -> &mut Slot {
        &mut self.slots[usize::from(y) * usize::from(self.width) + usize::from(x)]
    }

    /// The cursor position, as (column, row).
    #[must_use]
    pub fn cursor(&self) -> (u16, u16) {
        (self.x, self.y)
    }

    #[must_use]
    pub fn cursor_visible(&self) -> bool {
        self.cursor_visible
    }

    /// Whether the alternate screen is active.
    #[must_use]
    pub fn alternate(&self) -> bool {
        self.alternate
    }

    /// The style of a cell.
    #[must_use]
    pub fn style(&self, x: u16, y: u16) -> Style {
        self.slot(x, y).style
    }

    /// The text of a cell.
    #[must_use]
    pub fn symbol(&self, x: u16, y: u16) -> &str {
        &self.slot(x, y).text
    }

    /// The text of the screen, one line per row, without trailing spaces.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for y in 0..self.height {
            let start = out.len();
            for x in 0..self.width {
                out.push_str(&self.slot(x, y).text);
            }
            let trimmed = out[start..].trim_end().len();
            out.truncate(start + trimmed);
            out.push('\n');
        }
        out
    }

    /// The screen as a buffer, for comparing with frames.
    #[must_use]
    pub fn to_buffer(&self) -> Buffer {
        let mut buffer = Buffer::new(self.width, self.height);
        for y in 0..self.height {
            for x in 0..self.width {
                let slot = self.slot(x, y);
                if slot.width > 0 {
                    buffer.set_str(x, y, &slot.text, slot.style, u16::from(slot.width));
                }
            }
        }
        buffer
    }

    /// Interprets output.
    pub fn feed(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.byte(byte);
        }
    }

    fn byte(&mut self, byte: u8) {
        match self.state {
            State::Ground => self.ground(byte),
            State::Escape => match byte {
                b'[' => {
                    self.params.clear();
                    self.state = State::Csi;
                }
                b']' | b'P' | b'_' | b'^' => {
                    self.params.clear();
                    self.state = State::Osc;
                }
                b'(' | b')' | b'#' => self.state = State::SkipOne,
                _ => self.state = State::Ground,
            },
            State::SkipOne => self.state = State::Ground,
            State::Csi => {
                if (0x40..=0x7E).contains(&byte) {
                    self.state = State::Ground;
                    let params = std::mem::take(&mut self.params);
                    self.csi(&params, byte);
                } else {
                    self.params.push(byte);
                }
            }
            State::Osc => match byte {
                0x07 => self.state = State::Ground,
                0x1B => self.state = State::OscEscape,
                _ => {}
            },
            State::OscEscape => self.state = if byte == b'\\' { State::Ground } else { State::Osc },
        }
    }

    fn ground(&mut self, byte: u8) {
        if !self.utf8.is_empty() || byte >= 0x80 {
            self.utf8.push(byte);
            match std::str::from_utf8(&self.utf8) {
                Ok(s) => {
                    let c = s.chars().next().unwrap_or('\u{FFFD}');
                    self.utf8.clear();
                    self.print(c);
                }
                Err(e) if e.error_len().is_some() => {
                    self.utf8.clear();
                    self.print('\u{FFFD}');
                }
                Err(_) => {}
            }
            return;
        }
        match byte {
            0x1B => self.state = State::Escape,
            b'\r' => {
                self.x = 0;
                self.wrap_pending = false;
            }
            b'\n' => self.line_feed(),
            0x08 => {
                self.x = self.x.saturating_sub(1);
                self.wrap_pending = false;
            }
            0x20..=0x7E => self.print(char::from(byte)),
            _ => {}
        }
    }

    fn line_feed(&mut self) {
        self.wrap_pending = false;
        if self.y + 1 < self.height {
            self.y += 1;
        } else {
            let width = usize::from(self.width);
            self.slots.drain(..width);
            self.slots.extend(std::iter::repeat_n(Slot::blank(self.pen), width));
        }
    }

    /// Blanks the cell at a position and the other half of a wide character there.
    fn erase_at(&mut self, x: u16, y: u16) {
        let pen = self.pen;
        match self.slot(x, y).width {
            0 if x > 0 => *self.slot_mut(x - 1, y) = Slot::blank(pen),
            2 if x + 1 < self.width => *self.slot_mut(x + 1, y) = Slot::blank(pen),
            _ => {}
        }
        *self.slot_mut(x, y) = Slot::blank(pen);
    }

    fn print(&mut self, c: char) {
        let width = char_width(c);
        if width == 0 {
            // A combining character joins the cell before the cursor.
            if (c as u32) < 0xA0 {
                return;
            }
            let (x, y) = if self.wrap_pending {
                (self.x, self.y)
            } else if self.x > 0 {
                (self.x - 1, self.y)
            } else {
                return;
            };
            let x = if self.slot(x, y).width == 0 && x > 0 { x - 1 } else { x };
            let room = x + 1 < self.width;
            let slot = self.slot_mut(x, y);
            slot.text.push(c);
            // An emoji presentation selector widens a narrow pictograph.
            if c == '\u{FE0F}' && slot.width == 1 && str_width(&slot.text) == 2 && room {
                slot.width = 2;
                let style = slot.style;
                *self.slot_mut(x + 1, y) = Slot { text: String::new(), width: 0, style };
                self.x = (x + 2).min(self.width - 1);
                self.wrap_pending = x + 2 >= self.width;
            }
            return;
        }
        if self.joins_previous(c) {
            return;
        }
        if self.wrap_pending {
            self.x = 0;
            self.line_feed();
        }
        if width == 2 && self.x + 1 >= self.width {
            // Does not fit: the terminal wraps it to the next line.
            self.erase_at(self.x, self.y);
            self.x = 0;
            self.line_feed();
        }
        let (x, y) = (self.x, self.y);
        self.erase_at(x, y);
        if width == 2 {
            self.erase_at(x + 1, y);
        }
        *self.slot_mut(x, y) = Slot { text: c.to_string(), width, style: self.pen };
        if width == 2 {
            *self.slot_mut(x + 1, y) = Slot { text: String::new(), width: 0, style: self.pen };
        }
        let after = x + u16::from(width);
        if after >= self.width {
            self.x = self.width - 1;
            self.wrap_pending = true;
        } else {
            self.x = after;
        }
    }

    /// Joins `c` to the cluster before the cursor where terminals with grapheme support
    /// do: a pictograph after a joiner, a skin tone after a pictograph, and the second
    /// regional indicator of a flag.
    fn joins_previous(&mut self, c: char) -> bool {
        let (x, y) = if self.wrap_pending {
            (self.x, self.y)
        } else if self.x > 0 {
            (self.x - 1, self.y)
        } else {
            return false;
        };
        let x = if self.slot(x, y).width == 0 && x > 0 { x - 1 } else { x };
        let slot = self.slot(x, y);
        let Some(last) = slot.text.chars().last() else { return false };
        let first = slot.text.chars().next().unwrap_or(' ');
        let joins = (last == '\u{200D}' && is_pictographic(c))
            || (is_skin_tone(c) && is_pictographic(first))
            || (is_regional_indicator(c) && is_regional_indicator(first) && slot.text.chars().count() == 1);
        if !joins {
            return false;
        }
        let narrow = slot.width == 1;
        let style = slot.style;
        self.slot_mut(x, y).text.push(c);
        if narrow && x + 1 < self.width {
            self.slot_mut(x, y).width = 2;
            *self.slot_mut(x + 1, y) = Slot { text: String::new(), width: 0, style };
            self.x = (x + 2).min(self.width - 1);
            self.wrap_pending = x + 2 >= self.width;
        }
        true
    }

    fn csi(&mut self, raw: &[u8], last: u8) {
        let private = raw.first().is_some_and(|b| matches!(b, b'?' | b'<' | b'>' | b'='));
        let text = std::str::from_utf8(raw).unwrap_or("");
        let text = if private { &text[1..] } else { text };
        let params: Vec<u16> =
            text.split(';').map(|p| p.split(':').next().unwrap_or("").parse().unwrap_or(0)).collect();
        let param = |i: usize, default: u16| params.get(i).copied().filter(|&p| p != 0).unwrap_or(default);
        if private {
            if raw[0] == b'?' && matches!(last, b'h' | b'l') {
                for &mode in &params {
                    match mode {
                        25 => self.cursor_visible = last == b'h',
                        1049 | 1047 | 47 => {
                            self.alternate = last == b'h';
                            self.slots.fill(Slot::blank(Style::DEFAULT));
                        }
                        _ => {}
                    }
                }
            }
            return;
        }
        let (w, h) = (self.width, self.height);
        self.wrap_pending = false;
        match last {
            b'H' | b'f' => {
                self.y = (param(0, 1) - 1).min(h - 1);
                self.x = (param(1, 1) - 1).min(w - 1);
            }
            b'A' => self.y = self.y.saturating_sub(param(0, 1)),
            b'B' => self.y = (self.y + param(0, 1)).min(h - 1),
            b'C' => self.x = (self.x + param(0, 1)).min(w - 1),
            b'D' => self.x = self.x.saturating_sub(param(0, 1)),
            b'G' => self.x = (param(0, 1) - 1).min(w - 1),
            b'd' => self.y = (param(0, 1) - 1).min(h - 1),
            b'J' => {
                let start = usize::from(self.y) * usize::from(w) + usize::from(self.x);
                let range = match params.first().copied().unwrap_or(0) {
                    0 => start..self.slots.len(),
                    1 => 0..start + 1,
                    _ => 0..self.slots.len(),
                };
                let pen = self.pen;
                self.slots[range].fill(Slot::blank(pen));
            }
            b'K' => {
                let (from, to) = match params.first().copied().unwrap_or(0) {
                    0 => (self.x, w),
                    1 => (0, self.x + 1),
                    _ => (0, w),
                };
                for x in from..to {
                    self.erase_at(x, self.y);
                }
            }
            b'm' => self.sgr(&params),
            _ => {}
        }
    }

    fn sgr(&mut self, params: &[u16]) {
        let mut i = 0;
        let pen = &mut self.pen;
        while i < params.len() {
            let set = |pen: &mut Style, a: Attrs| pen.attrs = pen.attrs | a;
            let clear =
                |pen: &mut Style, a: Attrs| pen.attrs = Attrs::from_bits(pen.attrs.bits() & !a.bits());
            match params[i] {
                0 => *pen = Style::DEFAULT,
                1 => set(pen, Attrs::BOLD),
                2 => set(pen, Attrs::DIM),
                3 => set(pen, Attrs::ITALIC),
                4 => set(pen, Attrs::UNDERLINE),
                7 => set(pen, Attrs::REVERSE),
                9 => set(pen, Attrs::STRIKE),
                22 => clear(pen, Attrs::BOLD | Attrs::DIM),
                23 => clear(pen, Attrs::ITALIC),
                24 => clear(pen, Attrs::UNDERLINE),
                27 => clear(pen, Attrs::REVERSE),
                29 => clear(pen, Attrs::STRIKE),
                n @ 30..=37 => pen.fg = Color::Indexed((n - 30) as u8),
                39 => pen.fg = Color::Reset,
                n @ 40..=47 => pen.bg = Color::Indexed((n - 40) as u8),
                49 => pen.bg = Color::Reset,
                n @ 90..=97 => pen.fg = Color::Indexed((n - 90 + 8) as u8),
                n @ 100..=107 => pen.bg = Color::Indexed((n - 100 + 8) as u8),
                n @ (38 | 48) => {
                    let color = match params.get(i + 1) {
                        Some(5) => {
                            let c = Color::Indexed(params.get(i + 2).copied().unwrap_or(0) as u8);
                            i += 2;
                            c
                        }
                        Some(2) => {
                            let at = |k: usize| params.get(i + k).copied().unwrap_or(0) as u8;
                            let c = Color::Rgb(at(2), at(3), at(4));
                            i += 4;
                            c
                        }
                        _ => Color::Reset,
                    };
                    if n == 38 {
                        pen.fg = color;
                    } else {
                        pen.bg = color;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Screen;
    use crate::style::{Color, Style};

    #[test]
    fn text_moves_and_erases() {
        let mut screen = Screen::new(10, 3);
        screen.feed(b"hello\r\nworld\x1b[1;3HX\x1b[3;1H\x1b[31mred\x1b[0m");
        assert_eq!(screen.to_text(), "heXlo\nworld\nred\n");
        assert_eq!(screen.style(0, 2), Style::DEFAULT.fg(Color::Indexed(1)));
        screen.feed(b"\x1b[2;2H\x1b[K\x1b[1;1H\x1b[2C!");
        assert_eq!(screen.to_text(), "he!lo\nw\nred\n");
        screen.feed(b"\x1b[2J");
        assert_eq!(screen.to_text(), "\n\n\n");
    }

    #[test]
    fn wide_characters_and_wrapping() {
        let mut screen = Screen::new(5, 2);
        screen.feed("ab中".as_bytes());
        assert_eq!(screen.cursor(), (4, 0));
        screen.feed("文".as_bytes());
        assert_eq!(screen.to_text(), "ab中\n文\n");
        screen.feed("\x1b[1;4Hx".as_bytes());
        assert_eq!(screen.to_text(), "ab x\n文\n", "half of a wide character erases it");
        screen.feed("\x1b[1;5Hyz".as_bytes());
        assert_eq!(screen.to_text(), "ab xy\nz\n", "the last column wraps lazily");
    }

    #[test]
    fn modes_and_osc() {
        let mut screen = Screen::new(4, 1);
        screen.feed(b"\x1b[?1049h\x1b[?25l\x1b]11;?\x1b\\\x1b]0;title\x07ok");
        assert!(screen.alternate() && !screen.cursor_visible());
        assert_eq!(screen.to_text(), "ok\n");
    }
}
