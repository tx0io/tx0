//! Rectangles and dividing them into rows and columns.

/// A rectangle of cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub struct Rect {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
}

impl Rect {
    #[must_use]
    pub const fn new(x: u16, y: u16, width: u16, height: u16) -> Self {
        Self { x, y, width, height }
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.width == 0 || self.height == 0
    }

    /// The column after the rectangle.
    #[must_use]
    pub const fn right(self) -> u16 {
        self.x.saturating_add(self.width)
    }

    /// The row after the rectangle.
    #[must_use]
    pub const fn bottom(self) -> u16 {
        self.y.saturating_add(self.height)
    }

    #[must_use]
    pub const fn contains(self, x: u16, y: u16) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }

    /// The rectangle without a margin of `n` cells on every side.
    #[must_use]
    pub fn inner(self, n: u16) -> Self {
        let width = self.width.saturating_sub(2 * n);
        let height = self.height.saturating_sub(2 * n);
        Self { x: self.x + n.min(self.width / 2), y: self.y + n.min(self.height / 2), width, height }
    }

    #[must_use]
    pub fn intersection(self, other: Self) -> Self {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        Self { x, y, width: right.saturating_sub(x), height: bottom.saturating_sub(y) }
    }

    /// A rectangle of at most `width` by `height`, centered in this one.
    #[must_use]
    pub fn centered(self, width: u16, height: u16) -> Self {
        let width = width.min(self.width);
        let height = height.min(self.height);
        Self { x: self.x + (self.width - width) / 2, y: self.y + (self.height - height) / 2, width, height }
    }

    /// Row `i` of the rectangle, one cell high.
    #[must_use]
    pub fn row(self, i: u16) -> Self {
        Self { x: self.x, y: self.y + i, width: self.width, height: u16::from(i < self.height) }
    }

    /// Splits off `n` rows at the top: (top, rest).
    #[must_use]
    pub fn take_top(self, n: u16) -> (Self, Self) {
        let n = n.min(self.height);
        (Self { height: n, ..self }, Self { y: self.y + n, height: self.height - n, ..self })
    }

    /// Splits off `n` rows at the bottom: (rest, bottom).
    #[must_use]
    pub fn take_bottom(self, n: u16) -> (Self, Self) {
        let n = n.min(self.height);
        (Self { height: self.height - n, ..self }, Self { y: self.bottom() - n, height: n, ..self })
    }

    /// Splits the rectangle by `constraints` along `direction`.
    #[must_use]
    pub fn split(self, direction: Direction, constraints: &[Constraint]) -> Vec<Self> {
        split(self, direction, constraints)
    }
}

/// How much of the space a part takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Constraint {
    /// Exactly this many cells.
    Length(u16),
    /// This share of the whole, in percent.
    Percent(u16),
    /// At least this many cells, and an equal share of what is left when nothing fills.
    Min(u16),
    /// A share of the space that is left, by weight.
    Fill(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Direction {
    /// Side by side: columns.
    Horizontal,
    /// One above the other: rows.
    Vertical,
}

/// Divides `area` into consecutive parts. Fixed sizes come first: lengths, percentages and
/// minimums. When they do not fit, the parts at the end shrink first. What is left goes to
/// the `Fill` parts by weight, or, without any, to the `Min` parts in equal shares. The
/// parts tile a prefix of the area, and all of it when some part fills or has a minimum.
#[must_use]
pub fn split(area: Rect, direction: Direction, constraints: &[Constraint]) -> Vec<Rect> {
    let total = match direction {
        Direction::Horizontal => area.width,
        Direction::Vertical => area.height,
    };
    let mut sizes: Vec<u16> = constraints
        .iter()
        .map(|c| match *c {
            Constraint::Length(n) | Constraint::Min(n) => n.min(total),
            Constraint::Percent(p) => (u32::from(total) * u32::from(p.min(100)) / 100) as u16,
            Constraint::Fill(_) => 0,
        })
        .collect();
    let mut used: u32 = sizes.iter().map(|&s| u32::from(s)).sum();
    for size in sizes.iter_mut().rev() {
        if used <= u32::from(total) {
            break;
        }
        let cut = (used - u32::from(total)).min(u32::from(*size)) as u16;
        *size -= cut;
        used -= u32::from(cut);
    }
    let left = total - used as u16;
    let weights: u32 =
        constraints.iter().map(|c| if let Constraint::Fill(w) = c { u32::from(*w).max(1) } else { 0 }).sum();
    if weights > 0 {
        let space = u32::from(left);
        let mut given = 0u32;
        let mut seen = 0u32;
        for (size, c) in sizes.iter_mut().zip(constraints) {
            if let Constraint::Fill(w) = c {
                seen += u32::from(*w).max(1);
                // Cumulative rounding: the shares add up to exactly the space.
                let upto = (space * seen).checked_div(weights).unwrap_or(0);
                *size += (upto - given) as u16;
                given = upto;
            }
        }
    } else {
        let mins = constraints.iter().filter(|c| matches!(c, Constraint::Min(_))).count() as u16;
        if let Some(share) = left.checked_div(mins) {
            let mut extra = left % mins;
            for (size, c) in sizes.iter_mut().zip(constraints) {
                if matches!(c, Constraint::Min(_)) {
                    *size += share + u16::from(extra > 0);
                    extra = extra.saturating_sub(1);
                }
            }
        }
    }
    let mut at = 0u16;
    sizes
        .into_iter()
        .map(|size| {
            let rect = match direction {
                Direction::Horizontal => Rect::new(area.x + at, area.y, size, area.height),
                Direction::Vertical => Rect::new(area.x, area.y + at, area.width, size),
            };
            at += size;
            rect
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Constraint, Direction, Rect, split};

    #[test]
    fn fixed_sizes_and_fills() {
        let area = Rect::new(0, 0, 100, 10);
        let parts = split(
            area,
            Direction::Horizontal,
            &[Constraint::Length(20), Constraint::Fill(1), Constraint::Fill(2), Constraint::Percent(10)],
        );
        let widths: Vec<u16> = parts.iter().map(|r| r.width).collect();
        assert_eq!(widths, [20, 23, 47, 10]);
        assert_eq!(parts[1].x, 20);
        assert_eq!(parts[3].right(), 100);
    }

    #[test]
    fn too_little_space_shrinks_the_end() {
        let parts = split(
            Rect::new(0, 0, 10, 30),
            Direction::Vertical,
            &[Constraint::Length(8), Constraint::Length(8), Constraint::Fill(1)],
        );
        let heights: Vec<u16> = parts.iter().map(|r| r.height).collect();
        assert_eq!(heights, [8, 8, 14]);
        let parts = split(
            Rect::new(0, 0, 10, 10),
            Direction::Vertical,
            &[Constraint::Length(8), Constraint::Length(8), Constraint::Fill(1)],
        );
        let heights: Vec<u16> = parts.iter().map(|r| r.height).collect();
        assert_eq!(heights, [8, 2, 0]);
    }

    #[test]
    fn minimums_share_what_is_left() {
        let parts =
            split(Rect::new(0, 0, 11, 1), Direction::Horizontal, &[Constraint::Min(2), Constraint::Min(3)]);
        let widths: Vec<u16> = parts.iter().map(|r| r.width).collect();
        assert_eq!(widths, [5, 6]);
    }

    #[test]
    fn parts_tile_the_area() {
        tx0_testkit::check("layout parts tile the area", 2000, |g| {
            let area = Rect::new(g.int_in(0..=50), g.int_in(0..=50), g.int_in(0..=300), g.int_in(0..=100));
            let direction = if g.bool() { Direction::Horizontal } else { Direction::Vertical };
            let constraints = g.vec(0..=6, |g| match g.below(4) {
                0 => Constraint::Length(g.int_in(0..=120)),
                1 => Constraint::Percent(g.int_in(0..=120)),
                2 => Constraint::Min(g.int_in(0..=60)),
                _ => Constraint::Fill(g.int_in(0..=5)),
            });
            let parts = split(area, direction, &constraints);
            assert_eq!(parts.len(), constraints.len());
            let (start, extent) = match direction {
                Direction::Horizontal => (area.x, area.width),
                Direction::Vertical => (area.y, area.height),
            };
            let mut at = start;
            for part in &parts {
                let (pos, size) = match direction {
                    Direction::Horizontal => (part.x, part.width),
                    Direction::Vertical => (part.y, part.height),
                };
                assert_eq!(pos, at, "parts are consecutive");
                at += size;
                assert_eq!(part.intersection(area), *part, "parts stay inside");
            }
            let fills = constraints.iter().any(|c| matches!(c, Constraint::Fill(_) | Constraint::Min(_)));
            if fills {
                assert_eq!(at, start + extent, "parts fill the area");
            }
            assert!(at <= start + extent);
        });
    }

    #[test]
    fn helpers() {
        let r = Rect::new(2, 3, 10, 6);
        assert_eq!(r.inner(1), Rect::new(3, 4, 8, 4));
        assert_eq!(r.centered(4, 2), Rect::new(5, 5, 4, 2));
        assert_eq!(r.take_top(2), (Rect::new(2, 3, 10, 2), Rect::new(2, 5, 10, 4)));
        assert_eq!(r.take_bottom(1).1, Rect::new(2, 8, 10, 1));
        assert!(r.contains(11, 8) && !r.contains(12, 8));
        assert_eq!(r.intersection(Rect::new(0, 0, 3, 4)), Rect::new(2, 3, 1, 1));
        assert!(Rect::new(20, 20, 1, 1).intersection(r).is_empty());
    }
}
