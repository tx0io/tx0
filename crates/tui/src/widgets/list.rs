//! A list that draws only the rows that are visible, so its length does not matter.

use crate::buffer::Buffer;
use crate::layout::Rect;
use crate::style::Style;

/// The selected row of a list and the first row shown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ListState {
    pub selected: usize,
    pub offset: usize,
}

/// Rows kept visible above and below the selection while moving, where there are any.
const MARGIN: usize = 2;

impl ListState {
    /// Selects row `index` of a list of `len` rows, clamped to the list.
    pub fn select(&mut self, index: usize, len: usize) {
        self.selected = index.min(len.saturating_sub(1));
    }

    /// Moves the selection by `delta` rows, stopping at the ends.
    pub fn move_by(&mut self, delta: isize, len: usize) {
        let target = self.selected.saturating_add_signed(delta);
        self.select(target, len);
    }

    /// Scrolls so that the selection is visible in `height` rows, with a margin.
    pub fn scroll_into_view(&mut self, height: usize, len: usize) {
        if height == 0 {
            return;
        }
        self.select(self.selected, len);
        let margin = MARGIN.min(height.saturating_sub(1) / 2);
        if self.selected < self.offset + margin {
            self.offset = self.selected.saturating_sub(margin);
        } else if self.selected + margin >= self.offset + height {
            self.offset = self.selected + margin + 1 - height;
        }
        self.offset = self.offset.min(len.saturating_sub(height));
    }

    /// Scrolls the view by `delta` rows without moving past the ends, and keeps the
    /// selection inside the view.
    pub fn scroll_by(&mut self, delta: isize, height: usize, len: usize) {
        self.offset = self.offset.saturating_add_signed(delta).min(len.saturating_sub(height));
        if self.selected < self.offset {
            self.selected = self.offset;
        } else if height > 0 && self.selected >= self.offset + height {
            self.selected = self.offset + height - 1;
        }
        self.select(self.selected, len);
    }
}

/// Draws the visible rows of a list of `len` rows into `area`: `row` is called for each
/// with the region of the row, its index and whether it is selected. With more rows than
/// fit, a scroll bar takes the last column. Returns the region the rows were drawn in.
pub fn list(
    buffer: &mut Buffer,
    area: Rect,
    state: &mut ListState,
    len: usize,
    track: Style,
    thumb: Style,
    mut row: impl FnMut(&mut Buffer, Rect, usize, bool),
) -> Rect {
    let height = usize::from(area.height);
    state.scroll_into_view(height, len);
    let scrolls = len > height && area.width > 1;
    let rows = if scrolls { Rect { width: area.width - 1, ..area } } else { area };
    for i in 0..height.min(len.saturating_sub(state.offset)) {
        let index = state.offset + i;
        row(buffer, rows.row(i as u16), index, index == state.selected);
    }
    if scrolls {
        let x = area.right() - 1;
        // The thumb is at least one row, and its position is exact at both ends.
        let size = (height * height).div_ceil(len).clamp(1, height);
        let room = height - size;
        let max_offset = len - height;
        let start = (state.offset * room).div_ceil(max_offset.max(1)).min(room);
        for i in 0..height {
            let on = i >= start && i < start + size;
            buffer.set_str(
                x,
                area.y + i as u16,
                if on { "┃" } else { "│" },
                if on { thumb } else { track },
                1,
            );
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::{ListState, list};
    use crate::buffer::Buffer;
    use crate::layout::Rect;
    use crate::style::Style;

    #[test]
    fn a_hundred_thousand_rows_draw_only_the_visible_ones() {
        let mut buffer = Buffer::new(12, 4);
        let mut state = ListState::default();
        state.select(99_999, 100_000);
        let mut drawn = Vec::new();
        list(
            &mut buffer,
            Rect::new(0, 0, 12, 4),
            &mut state,
            100_000,
            Style::DEFAULT,
            Style::DEFAULT,
            |b, r, i, s| {
                drawn.push(i);
                b.set_str(r.x, r.y, &format!("{}{i}", if s { ">" } else { " " }), Style::DEFAULT, r.width);
            },
        );
        assert_eq!(drawn, [99_996, 99_997, 99_998, 99_999]);
        assert_eq!(buffer.to_text(), " 99996     │\n 99997     │\n 99998     │\n>99999     ┃\n");
    }

    #[test]
    fn the_selection_stays_in_view_with_a_margin() {
        let mut state = ListState::default();
        for _ in 0..7 {
            state.move_by(1, 100);
            state.scroll_into_view(5, 100);
        }
        assert_eq!((state.selected, state.offset), (7, 5));
        state.move_by(-1000, 100);
        state.scroll_into_view(5, 100);
        assert_eq!((state.selected, state.offset), (0, 0));
        state.scroll_by(50, 5, 100);
        assert_eq!((state.selected, state.offset), (50, 50));
        state.scroll_by(1000, 5, 100);
        assert_eq!(state.offset, 95);
        state.select(3, 2);
        assert_eq!(state.selected, 1);
    }

    #[test]
    fn views_are_always_valid() {
        tx0_testkit::check("list views stay valid", 2000, |g| {
            let len = g.int_in(0..=300usize);
            let height = g.int_in(0..=40usize);
            let mut state = ListState { selected: g.int_in(0..=400), offset: g.int_in(0..=400) };
            for _ in 0..g.int_in(1..=6u32) {
                match g.below(3) {
                    0 => state.move_by(g.int_in(-50..=50isize), len),
                    1 => state.scroll_by(g.int_in(-50..=50isize), height, len),
                    _ => state.select(g.int_in(0..=400), len),
                }
                state.scroll_into_view(height, len);
                if len > 0 && height > 0 {
                    assert!(state.selected < len);
                    assert!(state.offset <= state.selected && state.selected < state.offset + height);
                    assert!(state.offset + height <= len.max(height));
                }
            }
        });
    }
}
