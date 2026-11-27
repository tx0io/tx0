//! How many columns text takes in a terminal.
//!
//! A cell holds a grapheme cluster: a character with the marks that combine with it. The
//! clusters here are the ones terminals agree on: a base with following zero-width
//! characters, emoji joined by U+200D, an emoji with a skin tone, and pairs of regional
//! indicators (flags). A variation selector 16 asks for emoji presentation, which makes a
//! narrow pictograph wide.

use crate::width_table::{PICTOGRAPHIC, WIDE, ZERO};

const ZWJ: char = '\u{200D}';
const VS16: char = '\u{FE0F}';

fn in_table(table: &[(u32, u32)], c: char) -> bool {
    let c = c as u32;
    table
        .binary_search_by(|&(start, end)| {
            if end < c {
                std::cmp::Ordering::Less
            } else if start > c {
                std::cmp::Ordering::Greater
            } else {
                std::cmp::Ordering::Equal
            }
        })
        .is_ok()
}

/// The columns of a character on its own: 0, 1 or 2. Control characters have no width.
#[must_use]
pub fn char_width(c: char) -> u8 {
    let code = c as u32;
    if code < 0x7F {
        return u8::from(code >= 0x20);
    }
    if code < 0xA0 {
        return 0;
    }
    if in_table(ZERO, c) {
        0
    } else if in_table(WIDE, c) {
        2
    } else {
        1
    }
}

pub(crate) fn is_pictographic(c: char) -> bool {
    (c as u32) >= 0xA9 && in_table(PICTOGRAPHIC, c)
}

pub(crate) fn is_regional_indicator(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

pub(crate) fn is_skin_tone(c: char) -> bool {
    ('\u{1F3FB}'..='\u{1F3FF}').contains(&c)
}

/// The columns of a string: the sum of the widths of its clusters.
#[must_use]
pub fn str_width(s: &str) -> usize {
    if s.is_ascii() {
        return s.bytes().filter(|b| (0x20..0x7F).contains(b)).count();
    }
    graphemes(s).map(|(_, w)| usize::from(w)).sum()
}

/// The clusters of `s` with their widths.
#[must_use]
pub fn graphemes(s: &str) -> Graphemes<'_> {
    Graphemes { rest: s }
}

/// An iterator over clusters and their widths, from [`graphemes`].
#[derive(Clone, Debug)]
pub struct Graphemes<'a> {
    rest: &'a str,
}

impl<'a> Iterator for Graphemes<'a> {
    type Item = (&'a str, u8);

    fn next(&mut self) -> Option<Self::Item> {
        let mut chars = self.rest.char_indices();
        let (_, first) = chars.next()?;
        let mut width = char_width(first);
        let mut end = first.len_utf8();
        let mut previous = first;
        let mut flag_open = is_regional_indicator(first);
        let emoji_base = is_pictographic(first);
        for (i, c) in chars {
            let joins = if c == ZWJ {
                true
            } else if previous == ZWJ {
                is_pictographic(c)
            } else if flag_open && is_regional_indicator(c) {
                flag_open = false;
                width = 2;
                true
            } else if is_skin_tone(c) {
                emoji_base
            } else {
                // Control characters never join: they would hide a line break.
                char_width(c) == 0 && (c as u32) >= 0xA0
            };
            if !joins {
                break;
            }
            if c == VS16 && emoji_base {
                width = 2;
            }
            end = i + c.len_utf8();
            previous = c;
        }
        let (cluster, rest) = self.rest.split_at(end);
        self.rest = rest;
        Some((cluster, width))
    }
}

/// The longest prefix of `s` that fits in `max` columns, and its width.
#[must_use]
pub fn truncate(s: &str, max: usize) -> (&str, usize) {
    let mut used = 0;
    let mut end = 0;
    for (cluster, width) in graphemes(s) {
        let width = usize::from(width);
        if used + width > max {
            break;
        }
        used += width;
        end += cluster.len();
    }
    (&s[..end], used)
}

#[cfg(test)]
mod tests {
    use super::{char_width, graphemes, str_width, truncate};

    #[test]
    fn widths_of_characters() {
        assert_eq!(char_width('a'), 1);
        assert_eq!(char_width('\t'), 0);
        assert_eq!(char_width('\u{7F}'), 0);
        assert_eq!(char_width('\u{9B}'), 0);
        assert_eq!(char_width('é'), 1);
        assert_eq!(char_width('\u{301}'), 0, "combining acute accent");
        assert_eq!(char_width('\u{20DD}'), 0, "enclosing circle");
        assert_eq!(char_width('\u{200B}'), 0, "zero width space");
        assert_eq!(char_width('\u{AD}'), 1, "soft hyphen");
        assert_eq!(char_width('中'), 2);
        assert_eq!(char_width('ｱ'), 1, "halfwidth katakana");
        assert_eq!(char_width('Ａ'), 2, "fullwidth A");
        assert_eq!(char_width('가'), 2, "Hangul syllable");
        assert_eq!(char_width('\u{1160}'), 0, "Hangul medial vowel");
        assert_eq!(char_width('😀'), 2);
        assert_eq!(char_width('⌚'), 2, "emoji presentation by default");
        assert_eq!(char_width('❤'), 1, "text presentation by default");
        assert_eq!(char_width('\u{3FFFD}'), 2, "plane 3 defaults to wide");
        assert_eq!(char_width('─'), 1, "box drawing");
        assert_eq!(char_width('…'), 1, "ambiguous counts as narrow");
    }

    #[test]
    fn clusters() {
        let clusters: Vec<(&str, u8)> = graphemes("e\u{301}x").collect();
        assert_eq!(clusters, [("e\u{301}", 1), ("x", 1)]);
        let heart: Vec<(&str, u8)> = graphemes("❤\u{FE0F}!").collect();
        assert_eq!(heart, [("❤\u{FE0F}", 2), ("!", 1)]);
        let family = "👨\u{200D}👩\u{200D}👧";
        assert_eq!(graphemes(family).collect::<Vec<_>>(), [(family, 2)]);
        let thumbs = "👍🏽";
        assert_eq!(graphemes(thumbs).collect::<Vec<_>>(), [(thumbs, 2)]);
        let flags = "🇩🇪🇫🇷";
        assert_eq!(graphemes(flags).collect::<Vec<_>>(), [("🇩🇪", 2), ("🇫🇷", 2)]);
        assert_eq!(graphemes("a\nb").count(), 3, "a line break never joins");
        assert_eq!(str_width("中文 ok"), 7);
        assert_eq!(str_width("a\tb"), 2);
    }

    #[test]
    fn truncation_never_splits_a_wide_character() {
        assert_eq!(truncate("中文", 3), ("中", 2));
        assert_eq!(truncate("abc", 2), ("ab", 2));
        assert_eq!(truncate("e\u{301}e", 1), ("e\u{301}", 1));
    }

    #[test]
    fn clusters_tile_the_text() {
        tx0_testkit::check("clusters tile the text", 500, |g| {
            let s = g.string(0..=24);
            let joined: String = graphemes(&s).map(|(c, _)| c).collect();
            assert_eq!(joined, s);
            assert!(graphemes(&s).all(|(c, w)| !c.is_empty() && w <= 2));
            let (prefix, used) = truncate(&s, 7);
            assert!(used <= 7 && s.starts_with(prefix));
        });
    }
}
