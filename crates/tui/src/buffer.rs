//! A grid of cells: what one frame shows.

use crate::layout::Rect;
use crate::style::Style;
use crate::width::graphemes;

/// The longest cluster a cell keeps in place; longer ones, which are rare emoji sequences,
/// are shortened to their first character.
const INLINE: usize = 22;

/// One cell: a grapheme cluster and its style. A wide cluster occupies its cell and the
/// next, which is then a continuation with width 0 and no text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    bytes: [u8; INLINE],
    len: u8,
    width: u8,
    pub style: Style,
}

impl std::fmt::Debug for Cell {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}/{}", self.symbol(), self.width)
    }
}

impl Default for Cell {
    fn default() -> Self {
        Self::BLANK
    }
}

impl Cell {
    pub const BLANK: Self = Self::ascii(b' ', Style::DEFAULT);

    const fn ascii(byte: u8, style: Style) -> Self {
        let mut bytes = [0; INLINE];
        bytes[0] = byte;
        Self { bytes, len: 1, width: 1, style }
    }

    const CONTINUATION: Self = Self { bytes: [0; INLINE], len: 0, width: 0, style: Style::DEFAULT };

    fn new(cluster: &str, width: u8, style: Style) -> Self {
        let mut text = cluster;
        if text.len() > INLINE {
            let first = text.chars().next().map_or(0, char::len_utf8);
            text = &text[..first];
        }
        let mut bytes = [0; INLINE];
        bytes[..text.len()].copy_from_slice(text.as_bytes());
        Self { bytes, len: text.len() as u8, width, style }
    }

    #[must_use]
    pub fn symbol(&self) -> &str {
        std::str::from_utf8(&self.bytes[..usize::from(self.len)]).unwrap_or(" ")
    }

    /// 1 for a normal cell, 2 for the first cell of a wide cluster, 0 for the second.
    #[must_use]
    pub fn width(&self) -> u8 {
        self.width
    }

    #[must_use]
    pub fn is_continuation(&self) -> bool {
        self.width == 0
    }
}

/// The cells of a rectangle of the screen, by rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buffer {
    width: u16,
    height: u16,
    cells: Vec<Cell>,
}

impl Buffer {
    #[must_use]
    pub fn new(width: u16, height: u16) -> Self {
        Self { width, height, cells: vec![Cell::BLANK; usize::from(width) * usize::from(height)] }
    }

    #[must_use]
    pub fn area(&self) -> Rect {
        Rect::new(0, 0, self.width, self.height)
    }

    #[must_use]
    pub fn width(&self) -> u16 {
        self.width
    }

    #[must_use]
    pub fn height(&self) -> u16 {
        self.height
    }

    /// Makes the buffer `width` by `height` and blank.
    pub fn resize(&mut self, width: u16, height: u16) {
        self.width = width;
        self.height = height;
        self.cells.clear();
        self.cells.resize(usize::from(width) * usize::from(height), Cell::BLANK);
    }

    /// Makes every cell blank.
    pub fn clear(&mut self) {
        self.cells.fill(Cell::BLANK);
    }

    fn index(&self, x: u16, y: u16) -> usize {
        usize::from(y) * usize::from(self.width) + usize::from(x)
    }

    /// # Panics
    ///
    /// If the position is outside the buffer.
    #[must_use]
    pub fn cell(&self, x: u16, y: u16) -> &Cell {
        assert!(x < self.width && y < self.height, "({x}, {y}) is outside the buffer");
        &self.cells[self.index(x, y)]
    }

    /// The cells of row `y`.
    #[must_use]
    pub fn row(&self, y: u16) -> &[Cell] {
        let start = self.index(0, y);
        &self.cells[start..start + usize::from(self.width)]
    }

    /// Writes one cluster at a position, keeping wide clusters whole: a wide cluster that
    /// does not fit becomes a space, and a cluster written over half of a wide one blanks
    /// the other half.
    fn put(&mut self, x: u16, y: u16, cluster: &str, width: u8, style: Style) {
        if x >= self.width || y >= self.height {
            return;
        }
        let i = self.index(x, y);
        if self.cells[i].width == 0 && x > 0 {
            let before = self.cells[i - 1];
            self.cells[i - 1] = Cell::ascii(b' ', before.style);
        }
        if self.cells[i].width == 2 && x + 1 < self.width {
            let after = self.cells[i + 1];
            self.cells[i + 1] = Cell::ascii(b' ', after.style);
        }
        if width == 2 {
            if x + 1 >= self.width {
                self.cells[i] = Cell::ascii(b' ', style);
                return;
            }
            if self.cells[i + 1].width == 2 && x + 2 < self.width {
                let after = self.cells[i + 2];
                self.cells[i + 2] = Cell::ascii(b' ', after.style);
            }
            self.cells[i] = Cell::new(cluster, 2, style);
            self.cells[i + 1] = Cell { style, ..Cell::CONTINUATION };
        } else {
            self.cells[i] = Cell::new(cluster, 1, style);
        }
    }

    /// Writes `text` from `(x, y)` on, at most `max` columns and never past the right edge,
    /// and returns the column after it. Control characters are shown as `�`, tabs as one
    /// space; expand tabs before if they matter.
    pub fn set_str(&mut self, x: u16, y: u16, text: &str, style: Style, max: u16) -> u16 {
        if y >= self.height {
            return x;
        }
        let end = x.saturating_add(max).min(self.width);
        let mut at = x;
        if text.is_ascii() {
            for &byte in text.as_bytes() {
                if at >= end {
                    break;
                }
                let byte = match byte {
                    b'\t' => b' ',
                    0x20..=0x7E => byte,
                    _ => {
                        self.put(at, y, "\u{FFFD}", 1, style);
                        at += 1;
                        continue;
                    }
                };
                let i = self.index(at, y);
                if self.cells[i].width == 1 {
                    self.cells[i] = Cell::ascii(byte, style);
                } else {
                    let mut s = [0u8; 1];
                    s[0] = byte;
                    self.put(at, y, std::str::from_utf8(&s).unwrap_or(" "), 1, style);
                }
                at += 1;
            }
            return at;
        }
        let mut based = String::new();
        for (cluster, width) in graphemes(text) {
            let (cluster, width) = match (cluster, width) {
                ("\t", _) => (" ", 1),
                (c, 0) if c.starts_with(|ch: char| ch.is_control()) => ("\u{FFFD}", 1),
                // A mark without a base is shown on a space, as terminals would attach it
                // to whatever is before it.
                (c, 0) => {
                    based.clear();
                    based.push(' ');
                    based.push_str(c);
                    (based.as_str(), 1)
                }
                other => other,
            };
            if at + u16::from(width) > end {
                break;
            }
            self.put(at, y, cluster, width, style);
            at += u16::from(width);
        }
        at
    }

    /// Changes the style of the cells of `area`, drawing `style` over each.
    pub fn patch_style(&mut self, area: Rect, style: Style) {
        let area = area.intersection(self.area());
        for y in area.y..area.bottom() {
            let start = self.index(area.x, y);
            for cell in &mut self.cells[start..start + usize::from(area.width)] {
                cell.style = cell.style.patch(style);
            }
        }
    }

    /// Sets the style of the cells of `area`, keeping their text.
    pub fn set_style(&mut self, area: Rect, style: Style) {
        let area = area.intersection(self.area());
        for y in area.y..area.bottom() {
            let start = self.index(area.x, y);
            for cell in &mut self.cells[start..start + usize::from(area.width)] {
                cell.style = style;
            }
        }
    }

    /// Fills `area` with blank cells of `style`.
    pub fn fill(&mut self, area: Rect, style: Style) {
        let area = area.intersection(self.area());
        if area.is_empty() {
            return;
        }
        // Halves of wide clusters at the edges would be left without their other half.
        for y in area.y..area.bottom() {
            self.put(area.x, y, " ", 1, style);
            self.put(area.right() - 1, y, " ", 1, style);
            let start = self.index(area.x, y);
            self.cells[start..start + usize::from(area.width)].fill(Cell::ascii(b' ', style));
        }
    }

    /// The text of the buffer, one line per row, without trailing spaces. Wide clusters
    /// appear once.
    #[must_use]
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for y in 0..self.height {
            let start = out.len();
            for cell in self.row(y) {
                out.push_str(cell.symbol());
            }
            let trimmed = out[start..].trim_end().len();
            out.truncate(start + trimmed);
            out.push('\n');
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::Buffer;
    use crate::layout::Rect;
    use crate::style::{Color, Style};

    #[test]
    fn text_is_clipped_at_the_edge_and_by_the_limit() {
        let mut buffer = Buffer::new(6, 2);
        assert_eq!(buffer.set_str(2, 0, "abcdef", Style::DEFAULT, 99), 6);
        assert_eq!(buffer.set_str(0, 1, "abcdef", Style::DEFAULT, 3), 3);
        assert_eq!(buffer.to_text(), "  abcd\nabc\n");
    }

    #[test]
    fn wide_clusters_stay_whole() {
        let mut buffer = Buffer::new(5, 1);
        buffer.set_str(0, 0, "中文x", Style::DEFAULT, 5);
        assert_eq!(buffer.to_text(), "中文x\n");
        assert!(buffer.cell(1, 0).is_continuation());
        // Overwriting the second half of a wide cluster blanks its first half.
        buffer.set_str(1, 0, "a", Style::DEFAULT, 1);
        assert_eq!(buffer.to_text(), " a文x\n");
        buffer.set_str(4, 0, "中", Style::DEFAULT, 5);
        assert_eq!(buffer.to_text(), " a文x\n", "a wide cluster that does not fit is left out");
        // Overwriting the first half blanks the second.
        buffer.set_str(2, 0, "b", Style::DEFAULT, 1);
        assert_eq!(buffer.to_text(), " ab x\n");
    }

    #[test]
    fn controls_marks_and_tabs() {
        let mut buffer = Buffer::new(8, 1);
        buffer.set_str(0, 0, "a\tb\u{1b}c\u{301}", Style::DEFAULT, 8);
        assert_eq!(buffer.to_text(), "a b\u{FFFD}c\u{301}\n");
    }

    #[test]
    fn styles_patch_and_fill() {
        let mut buffer = Buffer::new(4, 2);
        let red = Style::DEFAULT.fg(Color::Indexed(1));
        buffer.set_str(0, 0, "ab", red, 4);
        buffer.patch_style(Rect::new(1, 0, 3, 2), Style::DEFAULT.bg(Color::Indexed(4)));
        assert_eq!(buffer.cell(0, 0).style, red);
        assert_eq!(buffer.cell(1, 0).style, red.bg(Color::Indexed(4)));
        assert_eq!(buffer.cell(1, 0).symbol(), "b");
        buffer.fill(Rect::new(0, 0, 4, 1), red);
        assert_eq!(buffer.to_text(), "\n\n");
    }
}
