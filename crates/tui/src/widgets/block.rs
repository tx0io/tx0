//! A frame around a region, with titles in its top border.

use crate::buffer::Buffer;
use crate::layout::Rect;
use crate::style::Style;
use crate::widgets::text::Line;

/// The lines a frame is drawn with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Borders {
    /// No frame; titles take the first row.
    None,
    /// Thin lines with rounded corners.
    Rounded,
    /// Thin lines with square corners.
    Plain,
}

/// A frame with an optional title on the left and one on the right of its top border.
#[derive(Clone, Debug)]
pub struct Block<'a> {
    pub borders: Borders,
    pub title: Option<Line<'a>>,
    pub title_right: Option<Line<'a>>,
    pub border_style: Style,
    /// The style of the inside, which is filled with it.
    pub style: Style,
}

impl<'a> Block<'a> {
    #[must_use]
    pub fn new(borders: Borders) -> Self {
        Self { borders, title: None, title_right: None, border_style: Style::DEFAULT, style: Style::DEFAULT }
    }

    #[must_use]
    pub fn title(mut self, title: impl Into<Line<'a>>) -> Self {
        self.title = Some(title.into());
        self
    }

    #[must_use]
    pub fn title_right(mut self, title: impl Into<Line<'a>>) -> Self {
        self.title_right = Some(title.into());
        self
    }

    #[must_use]
    pub fn border_style(mut self, style: Style) -> Self {
        self.border_style = style;
        self
    }

    #[must_use]
    pub fn style(mut self, style: Style) -> Self {
        self.style = style;
        self
    }

    /// The region inside the frame.
    #[must_use]
    pub fn inner(&self, area: Rect) -> Rect {
        match self.borders {
            Borders::None if self.title.is_some() || self.title_right.is_some() => area.take_top(1).1,
            Borders::None => area,
            Borders::Rounded | Borders::Plain => area.inner(1),
        }
    }

    /// Draws the frame and fills the inside; returns the inside.
    pub fn render(&self, buffer: &mut Buffer, area: Rect) -> Rect {
        if area.is_empty() {
            return area;
        }
        buffer.fill(area, self.style);
        let (tl, tr, bl, br) = match self.borders {
            Borders::Rounded => ('╭', '╮', '╰', '╯'),
            _ => ('┌', '┐', '└', '┘'),
        };
        let style = self.style.patch(self.border_style);
        if self.borders != Borders::None && area.width >= 2 && area.height >= 2 {
            let mut top = String::with_capacity(usize::from(area.width) * 3);
            top.push(tl);
            top.extend(std::iter::repeat_n('─', usize::from(area.width - 2)));
            top.push(tr);
            buffer.set_str(area.x, area.y, &top, style, area.width);
            let mut bottom = String::with_capacity(top.len());
            bottom.push(bl);
            bottom.extend(std::iter::repeat_n('─', usize::from(area.width - 2)));
            bottom.push(br);
            buffer.set_str(area.x, area.bottom() - 1, &bottom, style, area.width);
            for y in area.y + 1..area.bottom() - 1 {
                buffer.set_str(area.x, y, "│", style, 1);
                buffer.set_str(area.right() - 1, y, "│", style, 1);
            }
        }
        let (start, width) = if self.borders == Borders::None {
            (area.x, area.width)
        } else {
            (area.x + 2, area.width.saturating_sub(4))
        };
        let mut used_right = 0;
        if let Some(title) = &self.title_right {
            let w = (title.width() as u16 + 2).min(width);
            let at = start + width - w;
            let mut padded = title.clone();
            padded.spans.insert(0, crate::widgets::Span::new(" ", style));
            padded.spans.push(crate::widgets::Span::new(" ", style));
            padded.render(buffer, at, area.y, w, 0);
            used_right = w + 1;
        }
        if let Some(title) = &self.title {
            let mut padded = title.clone();
            if self.borders != Borders::None {
                padded.spans.insert(0, crate::widgets::Span::new(" ", style));
                padded.spans.push(crate::widgets::Span::new(" ", style));
            }
            let x = if self.borders == Borders::None { start } else { start - 1 };
            padded.render(buffer, x, area.y, width.saturating_sub(used_right) + 1, 0);
        }
        self.inner(area)
    }
}

#[cfg(test)]
mod tests {
    use super::{Block, Borders};
    use crate::buffer::Buffer;

    #[test]
    fn frames_with_titles() {
        let mut buffer = Buffer::new(16, 4);
        let area = buffer.area();
        let inner = Block::new(Borders::Rounded).title("Files").title_right("12").render(&mut buffer, area);
        assert_eq!(inner, crate::layout::Rect::new(1, 1, 14, 2));
        assert_eq!(
            buffer.to_text(),
            "╭ Files ── 12 ─╮\n│              │\n│              │\n╰──────────────╯\n"
        );
    }
}
