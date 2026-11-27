//! Styled text: spans, lines, paragraphs and a status bar.

use std::borrow::Cow;

use crate::buffer::Buffer;
use crate::layout::Rect;
use crate::style::Style;
use crate::width::{graphemes, str_width};

/// Text in one style.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Span<'a> {
    pub text: Cow<'a, str>,
    pub style: Style,
}

impl<'a> Span<'a> {
    #[must_use]
    pub fn new(text: impl Into<Cow<'a, str>>, style: Style) -> Self {
        Self { text: text.into(), style }
    }

    #[must_use]
    pub fn raw(text: impl Into<Cow<'a, str>>) -> Self {
        Self { text: text.into(), style: Style::DEFAULT }
    }

    #[must_use]
    pub fn width(&self) -> usize {
        str_width(&self.text)
    }
}

/// A line of spans, with a style below them for the rest of the line.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Line<'a> {
    pub spans: Vec<Span<'a>>,
    pub style: Style,
}

impl<'a> Line<'a> {
    #[must_use]
    pub fn new(spans: Vec<Span<'a>>) -> Self {
        Self { spans, style: Style::DEFAULT }
    }

    #[must_use]
    pub fn raw(text: impl Into<Cow<'a, str>>) -> Self {
        Self::new(vec![Span::raw(text)])
    }

    #[must_use]
    pub fn styled(text: impl Into<Cow<'a, str>>, style: Style) -> Self {
        Self::new(vec![Span::new(text, style)])
    }

    pub fn push(&mut self, text: impl Into<Cow<'a, str>>, style: Style) {
        self.spans.push(Span::new(text, style));
    }

    #[must_use]
    pub fn width(&self) -> usize {
        self.spans.iter().map(Span::width).sum()
    }

    /// Draws the line from `(x, y)` in at most `max` columns, skipping the first `skip`
    /// columns of it, and returns the column after it. The line's style fills the rest of
    /// the `max` columns.
    pub fn render(&self, buffer: &mut Buffer, x: u16, y: u16, max: u16, skip: usize) -> u16 {
        let end = x.saturating_add(max).min(buffer.width());
        if self.style != Style::DEFAULT {
            buffer.fill(Rect::new(x, y, end.saturating_sub(x), 1), self.style);
        }
        let mut at = x;
        let mut skipped = 0usize;
        for span in &self.spans {
            if at >= end {
                break;
            }
            let style = self.style.patch(span.style);
            if skipped >= skip {
                at = buffer.set_str(at, y, &span.text, style, end - at);
                continue;
            }
            // Skip columns cluster by cluster; a wide cluster cut in half becomes a space.
            for (cluster, width) in graphemes(&span.text) {
                if at >= end {
                    break;
                }
                let width = usize::from(width);
                if skipped >= skip {
                    at = buffer.set_str(at, y, cluster, style, end - at);
                } else if skipped + width > skip {
                    at = buffer.set_str(at, y, " ", style, end - at);
                    skipped += width;
                    continue;
                }
                skipped += width;
            }
        }
        at
    }
}

impl<'a> From<&'a str> for Line<'a> {
    fn from(text: &'a str) -> Self {
        Self::raw(text)
    }
}

impl From<String> for Line<'_> {
    fn from(text: String) -> Self {
        Self::raw(text)
    }
}

/// Draws `lines` into `area` from line `scroll` on, without wrapping; `skip` columns of
/// each line are scrolled off to the left.
pub fn paragraph(buffer: &mut Buffer, area: Rect, lines: &[Line<'_>], scroll: usize, skip: usize) {
    for (row, line) in lines.iter().skip(scroll).take(usize::from(area.height)).enumerate() {
        line.render(buffer, area.x, area.y + row as u16, area.width, skip);
    }
}

/// A bar of one row: `left` from the left edge, `right` against the right edge, which
/// wins where they would overlap.
pub fn status_bar(buffer: &mut Buffer, area: Rect, left: &Line<'_>, right: &Line<'_>, style: Style) {
    if area.is_empty() {
        return;
    }
    buffer.fill(area.row(0), style);
    let right_width = (right.width() as u16).min(area.width);
    let left_max = area.width.saturating_sub(right_width).saturating_sub(u16::from(right_width > 0));
    let mut left = left.clone();
    left.style = style.patch(left.style);
    left.render(buffer, area.x, area.y, left_max, 0);
    let mut right = right.clone();
    right.style = style.patch(right.style);
    right.render(buffer, area.right() - right_width, area.y, right_width, 0);
}

#[cfg(test)]
mod tests {
    use super::{Line, Span, paragraph, status_bar};
    use crate::buffer::Buffer;
    use crate::layout::Rect;
    use crate::style::Style;

    #[test]
    fn lines_scroll_sideways_and_clip() {
        let mut buffer = Buffer::new(6, 3);
        let area = buffer.area();
        let lines =
            [Line::raw("abcdefgh"), Line::new(vec![Span::raw("中x"), Span::raw("yz")]), Line::raw("")];
        paragraph(&mut buffer, area, &lines, 0, 1);
        assert_eq!(buffer.to_text(), "bcdefg\n xyz\n\n");
    }

    #[test]
    fn status_bar_keeps_the_right_side() {
        let mut buffer = Buffer::new(20, 1);
        let left = Line::raw("a long left side that does not fit");
        status_bar(&mut buffer, Rect::new(0, 0, 20, 1), &left, &Line::raw("12 ms"), Style::DEFAULT);
        assert_eq!(buffer.to_text(), "a long left si 12 ms\n");
    }
}
