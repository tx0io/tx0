//! An overlay that lists keys and what they do.

use crate::buffer::Buffer;
use crate::layout::Rect;
use crate::style::Style;
use crate::widgets::block::{Block, Borders};
use crate::width::str_width;

/// A titled group of keys.
#[derive(Clone, Debug)]
pub struct HelpSection<'a> {
    pub title: &'a str,
    /// Keys and what they do.
    pub keys: &'a [(&'a str, &'a str)],
}

/// The overlay: sections side by side when they fit, else one below the other.
#[derive(Clone, Debug)]
pub struct Help<'a> {
    pub title: &'a str,
    pub sections: &'a [HelpSection<'a>],
    pub style: Style,
    pub border_style: Style,
    pub heading_style: Style,
    pub key_style: Style,
}

impl Help<'_> {
    fn section_width(section: &HelpSection<'_>) -> (usize, usize) {
        let keys = section.keys.iter().map(|(k, _)| str_width(k)).max().unwrap_or(0);
        let text = section.keys.iter().map(|(_, t)| str_width(t)).max().unwrap_or(0);
        (keys, keys + 2 + text.max(str_width(section.title).saturating_sub(keys + 2)))
    }

    /// Draws the overlay centered in `area`.
    pub fn render(&self, buffer: &mut Buffer, area: Rect) {
        let widths: Vec<(usize, usize)> = self.sections.iter().map(Self::section_width).collect();
        let heights: Vec<usize> = self.sections.iter().map(|s| s.keys.len() + 2).collect();
        let side_by_side: usize = widths.iter().map(|w| w.1 + 3).sum::<usize>() + 1;
        let columns = side_by_side + 2 <= usize::from(area.width);
        let (inner_w, inner_h) = if columns {
            (side_by_side, heights.iter().max().copied().unwrap_or(0))
        } else {
            (widths.iter().map(|w| w.1 + 4).max().unwrap_or(0), heights.iter().sum())
        };
        let outer = area.centered(inner_w as u16 + 2, inner_h as u16 + 2);
        let inner = Block::new(Borders::Rounded)
            .title(crate::widgets::Line::styled(self.title, self.heading_style))
            .title_right(crate::widgets::Line::styled("esc closes", self.border_style))
            .border_style(self.border_style)
            .style(self.style)
            .render(buffer, outer);
        let (mut x, mut y) = (inner.x + 2, inner.y + 1);
        for (section, (key_w, width)) in self.sections.iter().zip(&widths) {
            let max = inner.right().saturating_sub(x);
            buffer.set_str(x, y, section.title, self.style.patch(self.heading_style), max);
            for (row, (key, text)) in section.keys.iter().enumerate() {
                let line_y = y + 1 + row as u16;
                if line_y >= inner.bottom() {
                    break;
                }
                buffer.set_str(x, line_y, key, self.style.patch(self.key_style), max);
                let text_x = x + *key_w as u16 + 2;
                buffer.set_str(text_x, line_y, text, self.style, inner.right().saturating_sub(text_x));
            }
            if columns {
                x += *width as u16 + 3;
            } else {
                y += section.keys.len() as u16 + 2;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Help, HelpSection};
    use crate::buffer::Buffer;
    use crate::style::Style;

    #[test]
    fn sections_side_by_side() {
        let mut buffer = Buffer::new(50, 8);
        let area = buffer.area();
        let sections = [
            HelpSection { title: "Move", keys: &[("j k", "down, up"), ("g", "top")] },
            HelpSection { title: "Act", keys: &[("f", "fix")] },
        ];
        Help {
            title: "Keys",
            sections: &sections,
            style: Style::DEFAULT,
            border_style: Style::DEFAULT,
            heading_style: Style::DEFAULT,
            key_style: Style::DEFAULT,
        }
        .render(&mut buffer, area);
        let text = buffer.to_text();
        assert!(text.contains("│  Move            Act"), "{text}");
        assert!(text.contains("j k  down, up   f  fix"), "{text}");
        assert!(text.contains("g    top"), "{text}");
    }
}
