//! Writing frames to a terminal, as the difference to the frame before.
//!
//! The renderer keeps the frame the terminal shows. For the next one it writes only the
//! cells that differ. Within a row it moves the cursor only across cells that stay the
//! same, and rewrites a short gap instead when that is shorter than the move. Styles are
//! written only when they change. The whole frame is wrapped in a synchronized update
//! (mode 2026), which terminals that support it show at once and others ignore.

use std::fmt::Write as _;

use crate::buffer::{Buffer, Cell};
use crate::style::{Attrs, Color, ColorMode, Style};

/// Keeps what the terminal shows and writes the changes of each new frame.
#[derive(Debug)]
pub struct Renderer {
    shown: Buffer,
    mode: ColorMode,
    /// Whether the terminal's screen matches `shown`; false after a resize or a suspend.
    valid: bool,
    cursor_visible: Option<bool>,
    synchronized: bool,
}

impl Renderer {
    #[must_use]
    pub fn new(width: u16, height: u16, mode: ColorMode) -> Self {
        Self {
            shown: Buffer::new(width, height),
            mode,
            valid: false,
            cursor_visible: None,
            synchronized: true,
        }
    }

    #[must_use]
    pub fn mode(&self) -> ColorMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: ColorMode) {
        self.mode = mode;
        self.valid = false;
    }

    /// Whether to wrap frames in synchronized updates. On by default, since terminals that
    /// do not know the mode ignore it.
    pub fn set_synchronized(&mut self, on: bool) {
        self.synchronized = on;
    }

    /// The next frame clears the screen and draws everything.
    pub fn invalidate(&mut self) {
        self.valid = false;
        self.cursor_visible = None;
    }

    /// Writes `frame` to `out`, with the cursor at `cursor` or hidden.
    pub fn render(&mut self, frame: &Buffer, cursor: Option<(u16, u16)>, out: &mut Vec<u8>) {
        if self.synchronized {
            out.extend_from_slice(b"\x1b[?2026h");
        }
        if !self.valid || self.shown.width() != frame.width() || self.shown.height() != frame.height() {
            out.extend_from_slice(b"\x1b[0m\x1b[H\x1b[2J");
            self.shown.resize(frame.width(), frame.height());
            self.valid = true;
        }
        diff(&self.shown, frame, self.mode, out);
        match cursor {
            Some((x, y)) => {
                move_to(out, x, y);
                if self.cursor_visible != Some(true) {
                    out.extend_from_slice(b"\x1b[?25h");
                }
            }
            None if self.cursor_visible != Some(false) => out.extend_from_slice(b"\x1b[?25l"),
            None => {}
        }
        self.cursor_visible = Some(cursor.is_some());
        if self.synchronized {
            out.extend_from_slice(b"\x1b[?2026l");
        }
        self.shown.clone_from(frame);
    }
}

/// Writes what turns a screen showing `shown` into one showing `next`, which must have the
/// same size. Starts with an unknown cursor position and ends with default attributes.
pub(crate) fn diff(shown: &Buffer, next: &Buffer, mode: ColorMode, out: &mut Vec<u8>) {
    debug_assert_eq!((shown.width(), shown.height()), (next.width(), next.height()));
    let width = next.width();
    let mut pen = Style::DEFAULT;
    let mut cursor: Option<(u16, u16)> = None;
    for y in 0..next.height() {
        let (old, new) = (shown.row(y), next.row(y));
        let mut x = 0u16;
        while x < width {
            let i = usize::from(x);
            let cell = &new[i];
            if cell == &old[i] || cell.is_continuation() {
                x += 1;
                continue;
            }
            // Move there: by rewriting a short gap of unchanged cells in the current style,
            // by a relative move within the row, or absolutely.
            match cursor {
                Some((cx, cy)) if cy == y && cx == x => {}
                Some((cx, cy)) if cy == y && cx < x && gap_is_cheap(new, cx, x, pen) => {
                    for cell in &new[usize::from(cx)..i] {
                        out.extend_from_slice(cell.symbol().as_bytes());
                    }
                }
                Some((cx, cy)) if cy == y && cx < x => {
                    let _ = write!(Bytes(out), "\x1b[{}C", x - cx);
                }
                _ => move_to(out, x, y),
            }
            set_style(out, &mut pen, cell.style, mode);
            out.extend_from_slice(cell.symbol().as_bytes());
            let after = x + u16::from(cell.width());
            // Writing in the last column leaves the cursor in a pending wrap; never trust it.
            cursor = if after >= width { None } else { Some((after, y)) };
            x = after;
        }
    }
    if pen != Style::DEFAULT {
        out.extend_from_slice(b"\x1b[0m");
    }
}

/// Whether rewriting the cells from `from` to `to` costs less than a cursor move: few,
/// narrow, and in the current style, so no attribute has to change.
fn gap_is_cheap(row: &[Cell], from: u16, to: u16, pen: Style) -> bool {
    to - from <= 4 && row[usize::from(from)..usize::from(to)].iter().all(|c| c.width() == 1 && c.style == pen)
}

fn move_to(out: &mut Vec<u8>, x: u16, y: u16) {
    let _ = write!(Bytes(out), "\x1b[{};{}H", y + 1, x + 1);
}

/// Changes the terminal's attributes from `pen` to `style`, with the fewest parameters.
fn set_style(out: &mut Vec<u8>, pen: &mut Style, style: Style, mode: ColorMode) {
    let style = Style { fg: mode.map(style.fg), bg: mode.map(style.bg), attrs: style.attrs };
    if *pen == style {
        return;
    }
    let mut params = String::new();
    let removed = pen.attrs.bits() & !style.attrs.bits() != 0;
    let mut from = *pen;
    if removed {
        params.push('0');
        from = Style::DEFAULT;
    }
    for (attr, code) in [
        (Attrs::BOLD, "1"),
        (Attrs::DIM, "2"),
        (Attrs::ITALIC, "3"),
        (Attrs::UNDERLINE, "4"),
        (Attrs::REVERSE, "7"),
        (Attrs::STRIKE, "9"),
    ] {
        if style.attrs.contains(attr) && !from.attrs.contains(attr) {
            push_param(&mut params, code);
        }
    }
    if style.fg != from.fg {
        push_color(&mut params, style.fg, false);
    }
    if style.bg != from.bg {
        push_color(&mut params, style.bg, true);
    }
    if !params.is_empty() {
        let _ = write!(Bytes(out), "\x1b[{params}m");
    }
    *pen = style;
}

fn push_param(params: &mut String, code: &str) {
    if !params.is_empty() {
        params.push(';');
    }
    params.push_str(code);
}

fn push_color(params: &mut String, color: Color, background: bool) {
    let base = if background { 40 } else { 30 };
    let code = match color {
        Color::Reset => format!("{}", base + 9),
        Color::Indexed(i) if i < 8 => format!("{}", base + u16::from(i)),
        Color::Indexed(i) if i < 16 => format!("{}", base + 60 + u16::from(i - 8)),
        Color::Indexed(i) => format!("{};5;{i}", base + 8),
        Color::Rgb(r, g, b) => format!("{};2;{r};{g};{b}", base + 8),
    };
    push_param(params, &code);
}

/// `fmt::Write` into a byte vector.
struct Bytes<'a>(&'a mut Vec<u8>);

impl std::fmt::Write for Bytes<'_> {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.extend_from_slice(s.as_bytes());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Renderer, diff};
    use crate::buffer::Buffer;
    use crate::screen::Screen;
    use crate::style::{Attrs, Color, ColorMode, Style};

    fn rendered(shown: &Buffer, next: &Buffer) -> String {
        let mut out = Vec::new();
        diff(shown, next, ColorMode::TrueColor, &mut out);
        String::from_utf8(out).unwrap()
    }

    #[test]
    fn unchanged_frames_write_nothing() {
        let mut a = Buffer::new(10, 3);
        a.set_str(0, 1, "hello", Style::DEFAULT.fg(Color::Indexed(2)), 10);
        assert_eq!(rendered(&a, &a), "");
    }

    #[test]
    fn only_changed_cells_are_written() {
        let mut a = Buffer::new(20, 2);
        a.set_str(0, 0, "status: idle", Style::DEFAULT, 20);
        let mut b = a.clone();
        b.set_str(8, 0, "busy", Style::DEFAULT, 20);
        assert_eq!(rendered(&a, &b), "\x1b[1;9Hbusy");
    }

    #[test]
    fn short_gaps_are_rewritten_and_long_ones_skipped() {
        let mut a = Buffer::new(30, 1);
        a.set_str(0, 0, "abcdefghijklmnopqrstuvwxyz", Style::DEFAULT, 30);
        let mut b = a.clone();
        b.set_str(1, 0, "B", Style::DEFAULT, 1);
        b.set_str(4, 0, "E", Style::DEFAULT, 1);
        b.set_str(20, 0, "U", Style::DEFAULT, 1);
        assert_eq!(rendered(&a, &b), "\x1b[1;2HBcdE\x1b[15CU");
    }

    #[test]
    fn styles_are_written_when_they_change() {
        let a = Buffer::new(8, 1);
        let mut b = a.clone();
        let bold_red = Style::DEFAULT.fg(Color::Indexed(1)).bold();
        b.set_str(0, 0, "ab", bold_red, 8);
        b.set_str(2, 0, "c", Style::DEFAULT.fg(Color::Indexed(1)), 8);
        b.set_str(3, 0, "d", Style::DEFAULT.bg(Color::Rgb(1, 2, 3)), 8);
        assert_eq!(rendered(&a, &b), "\x1b[1;1H\x1b[1;31mab\x1b[0;31mc\x1b[39;48;2;1;2;3md\x1b[0m");
    }

    #[test]
    fn colors_fall_back() {
        let a = Buffer::new(2, 1);
        let mut b = a.clone();
        b.set_str(0, 0, "x", Style::DEFAULT.fg(Color::Rgb(255, 0, 0)).underline(), 2);
        let mut out = Vec::new();
        diff(&a, &b, ColorMode::Indexed256, &mut out);
        assert_eq!(String::from_utf8(out).unwrap(), "\x1b[1;1H\x1b[4;38;5;196mx\x1b[0m");
        let mut out = Vec::new();
        diff(&a, &b, ColorMode::None, &mut out);
        assert_eq!(String::from_utf8(out).unwrap(), "\x1b[1;1H\x1b[4mx\x1b[0m");
    }

    #[test]
    fn frames_are_synchronized_and_the_cursor_placed() {
        let mut renderer = Renderer::new(4, 2, ColorMode::TrueColor);
        let frame = Buffer::new(4, 2);
        let mut out = Vec::new();
        renderer.render(&frame, None, &mut out);
        assert_eq!(String::from_utf8_lossy(&out), "\x1b[?2026h\x1b[0m\x1b[H\x1b[2J\x1b[?25l\x1b[?2026l");
        out.clear();
        renderer.render(&frame, Some((2, 1)), &mut out);
        assert_eq!(String::from_utf8_lossy(&out), "\x1b[?2026h\x1b[2;3H\x1b[?25h\x1b[?2026l");
    }

    fn random_buffer(g: &mut tx0_testkit::Gen, width: u16, height: u16) -> Buffer {
        let mut buffer = Buffer::new(width, height);
        let texts = ["a", "bc", "中", "文字", "e\u{301}", "😀", " ", "──", "x y", "ｱ"];
        for _ in 0..g.int_in(0..=12u32) {
            let style = Style {
                fg: *g.pick(&[Color::Reset, Color::Indexed(1), Color::Indexed(12), Color::Rgb(9, 8, 7)]),
                bg: *g.pick(&[Color::Reset, Color::Indexed(4), Color::Rgb(200, 1, 1)]),
                attrs: Attrs::from_bits(g.int_in(0..=63u8)),
            };
            let x = g.int_in(0..=width.saturating_sub(1));
            let y = g.int_in(0..=height.saturating_sub(1));
            buffer.set_str(x, y, g.pick(&texts), style, width);
        }
        buffer
    }

    /// The central property: a terminal that showed one frame and receives the difference
    /// to the next shows the next, cell by cell and style by style.
    #[test]
    fn differences_reproduce_the_next_frame() {
        tx0_testkit::check("renderer differences reproduce the next frame", 1500, |g| {
            let width = g.int_in(1..=12u16);
            let height = g.int_in(1..=4u16);
            let mut renderer = Renderer::new(width, height, ColorMode::TrueColor);
            renderer.set_synchronized(g.bool());
            let mut screen = Screen::new(width, height);
            for _ in 0..g.int_in(1..=4u32) {
                let frame = random_buffer(g, width, height);
                let mut out = Vec::new();
                let cursor = g.bool().then(|| (g.int_in(0..=width - 1), g.int_in(0..=height - 1)));
                renderer.render(&frame, cursor, &mut out);
                screen.feed(&out);
                assert_eq!(
                    screen.to_text(),
                    frame.to_text(),
                    "text after {:?}",
                    String::from_utf8_lossy(&out)
                );
                for y in 0..height {
                    for x in 0..width {
                        let cell = frame.cell(x, y);
                        if !cell.is_continuation() {
                            assert_eq!(screen.style(x, y), cell.style, "style of ({x}, {y})");
                        }
                    }
                }
                assert_eq!(screen.cursor_visible(), cursor.is_some());
                if let Some(at) = cursor {
                    assert_eq!(screen.cursor(), at);
                }
            }
        });
    }
}
