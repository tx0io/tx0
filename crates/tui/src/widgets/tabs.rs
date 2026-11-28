//! A row of tab titles.

use crate::buffer::Buffer;
use crate::layout::Rect;
use crate::style::Style;
use crate::width::str_width;

/// Draws `titles` in a row, the selected one in `selected_style`, separated by a space,
/// and returns the region of each title, for mouse clicks.
pub fn tabs(
    buffer: &mut Buffer,
    area: Rect,
    titles: &[&str],
    selected: usize,
    style: Style,
    selected_style: Style,
) -> Vec<Rect> {
    let mut regions = Vec::with_capacity(titles.len());
    let mut x = area.x;
    for (i, title) in titles.iter().enumerate() {
        let width = (str_width(title) as u16 + 2).min(area.right().saturating_sub(x));
        let style = if i == selected { selected_style } else { style };
        let region = Rect::new(x, area.y, width, 1);
        buffer.fill(region, style);
        buffer.set_str(x + 1, area.y, title, style, width.saturating_sub(2));
        regions.push(region);
        x = (x + width + 1).min(area.right());
    }
    regions
}

#[cfg(test)]
mod tests {
    use super::tabs;
    use crate::buffer::Buffer;
    use crate::style::Style;

    #[test]
    fn titles_and_regions() {
        let mut buffer = Buffer::new(20, 1);
        let area = buffer.area();
        let regions = tabs(&mut buffer, area, &["Rule", "Fix"], 1, Style::DEFAULT, Style::DEFAULT.bold());
        assert_eq!(buffer.to_text(), " Rule   Fix\n");
        assert_eq!((regions[1].x, regions[1].width), (7, 5));
        assert!(buffer.cell(8, 0).style.attrs.contains(crate::style::Attrs::BOLD));
    }
}
