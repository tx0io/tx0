//! A row of labelled buttons, each with the key that presses it: `[f] Apply fix`.

use crate::buffer::Buffer;
use crate::layout::Rect;
use crate::style::Style;
use crate::width::str_width;

/// A button: the key that presses it, what it does, and how much it matters when the row
/// is too narrow for all of them. Lower ranks are kept first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ButtonSpec<'a> {
    pub key: &'a str,
    pub label: &'a str,
    pub rank: u8,
    /// Drawn in the emphasis style, for the default of a choice.
    pub emphasis: bool,
}

/// The styles of a row of buttons.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ButtonStyles {
    /// The brackets around the key.
    pub bracket: Style,
    pub key: Style,
    pub label: Style,
    /// A button with emphasis, as a whole.
    pub emphasis: Style,
}

/// Columns between two buttons.
const GAP: u16 = 2;

fn width(button: &ButtonSpec<'_>) -> u16 {
    if button.key.is_empty() {
        str_width(button.label) as u16 + 2
    } else {
        (str_width(button.key) + str_width(button.label) + 3) as u16
    }
}

/// Draws the buttons that fit in the row `area`, in their order, leaving out those of the
/// highest rank first; returns the region of each button, `None` for those left out.
pub fn buttons(
    buffer: &mut Buffer,
    area: Rect,
    buttons: &[ButtonSpec<'_>],
    styles: &ButtonStyles,
) -> Vec<Option<Rect>> {
    let mut kept = vec![true; buttons.len()];
    let total = |kept: &[bool]| -> u16 {
        let shown: Vec<u16> = buttons.iter().zip(kept).filter(|(_, k)| **k).map(|(b, _)| width(b)).collect();
        shown.iter().sum::<u16>() + GAP * (shown.len() as u16).saturating_sub(1)
    };
    while total(&kept) > area.width {
        // Leave out the last button of the highest rank still shown.
        let Some(drop) = (0..buttons.len()).filter(|&i| kept[i]).max_by_key(|&i| (buttons[i].rank, i)) else {
            break;
        };
        kept[drop] = false;
    }
    let mut regions = Vec::with_capacity(buttons.len());
    let mut x = area.x;
    for (button, kept) in buttons.iter().zip(kept) {
        if !kept || area.height == 0 {
            regions.push(None);
            continue;
        }
        let w = width(button).min(area.right().saturating_sub(x));
        let region = Rect::new(x, area.y, w, 1);
        let (bracket, key, label) = if button.emphasis {
            let e = styles.emphasis;
            (e, e, e)
        } else {
            (styles.bracket, styles.key, styles.label)
        };
        if button.emphasis {
            buffer.fill(region, styles.emphasis);
        }
        let end = region.right();
        let mut at = x;
        if button.key.is_empty() {
            at = buffer.set_str(at, area.y, " ", label, end - at);
        } else {
            at = buffer.set_str(at, area.y, "[", bracket, end - at);
            at = buffer.set_str(at, area.y, button.key, key, end.saturating_sub(at));
            at = buffer.set_str(at, area.y, "] ", bracket, end.saturating_sub(at));
        }
        buffer.set_str(at, area.y, button.label, label, end.saturating_sub(at));
        regions.push(Some(region));
        x = (x + w + GAP).min(area.right());
    }
    regions
}

/// The columns the buttons take when all are shown.
#[must_use]
pub fn buttons_width(buttons: &[ButtonSpec<'_>]) -> u16 {
    buttons.iter().map(width).sum::<u16>() + GAP * (buttons.len() as u16).saturating_sub(1)
}

#[cfg(test)]
mod tests {
    use super::{ButtonSpec, ButtonStyles, buttons, buttons_width};
    use crate::buffer::Buffer;
    use crate::style::Style;

    fn spec<'a>(key: &'a str, label: &'a str, rank: u8) -> ButtonSpec<'a> {
        ButtonSpec { key, label, rank, emphasis: false }
    }

    #[test]
    fn buttons_of_high_rank_give_way() {
        let row = [spec("f", "Apply fix", 0), spec("e", "Open in editor", 2), spec("?", "All keys", 1)];
        assert_eq!(buttons_width(&row), 13 + 2 + 18 + 2 + 12);
        let mut buffer = Buffer::new(40, 1);
        let area = buffer.area();
        let styles = ButtonStyles { emphasis: Style::DEFAULT.bold(), ..ButtonStyles::default() };
        let regions = buttons(&mut buffer, area, &row, &styles);
        assert_eq!(buffer.to_text(), "[f] Apply fix  [?] All keys\n");
        assert!(regions[1].is_none());
        let third = regions[2].unwrap();
        assert_eq!((third.x, third.width), (15, 12));
    }

    #[test]
    fn emphasis_and_buttons_without_key() {
        let mut buffer = Buffer::new(30, 1);
        let area = buffer.area();
        let row = [
            ButtonSpec { key: "Enter", label: "Apply", rank: 0, emphasis: true },
            ButtonSpec { key: "", label: "More", rank: 0, emphasis: false },
        ];
        let styles = ButtonStyles { emphasis: Style::DEFAULT.reverse(), ..ButtonStyles::default() };
        buttons(&mut buffer, area, &row, &styles);
        assert_eq!(buffer.to_text(), "[Enter] Apply   More\n");
        assert!(buffer.cell(1, 0).style.attrs.contains(crate::style::Attrs::REVERSE));
    }
}
