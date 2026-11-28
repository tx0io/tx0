//! The shapes of credentials, written as templates.
//!
//! A template is literal text with runs of characters in braces: `xyz_{alnum:36}` is the
//! text `xyz_` followed by exactly 36 letters and digits, `{hex:32-40}` is 32 to 40
//! lowercase hexadecimal digits, and `{b64:40+}` is at least 40 characters of base64. The
//! longest literal is the anchor that the matcher looks for; the rest is checked around it.
//! Literals are compared with their case, runs take the longest match that lets the rest of
//! the template match, and the characters just outside the match must not continue it, so a
//! longer string of the same characters is never taken for a credential.

/// A set of characters that a run may hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Class {
    /// `0-9a-f`
    Hex,
    /// `0-9A-F`
    UpperHex,
    /// `0-9a-fA-F`
    AnyHex,
    /// `0-9`
    Digit,
    /// `A-Za-z0-9`
    Alnum,
    /// `a-z0-9`
    Lower,
    /// `A-Z0-9`
    Upper,
    /// `A-Za-z`
    Alpha,
    /// `A-Za-z0-9+/`
    Base64,
    /// `A-Za-z0-9_-`
    Base64Url,
    /// `A-Z2-7`
    Base32,
    /// `A-Za-z0-9_-.`
    Token,
    /// `A-Za-z0-9_-.~`, the characters of an Azure client secret.
    Tilde,
    /// `A-Za-z0-9+/%`, base64 inside a URL query.
    Query,
}

impl Class {
    pub(crate) fn contains(self, b: u8) -> bool {
        match self {
            Self::Hex => b.is_ascii_digit() || (b'a'..=b'f').contains(&b),
            Self::UpperHex => b.is_ascii_digit() || (b'A'..=b'F').contains(&b),
            Self::AnyHex => b.is_ascii_hexdigit(),
            Self::Digit => b.is_ascii_digit(),
            Self::Alnum => b.is_ascii_alphanumeric(),
            Self::Lower => b.is_ascii_lowercase() || b.is_ascii_digit(),
            Self::Upper => b.is_ascii_uppercase() || b.is_ascii_digit(),
            Self::Alpha => b.is_ascii_alphabetic(),
            Self::Base64 => b.is_ascii_alphanumeric() || b == b'+' || b == b'/',
            Self::Base64Url => b.is_ascii_alphanumeric() || b == b'_' || b == b'-',
            Self::Base32 => b.is_ascii_uppercase() || (b'2'..=b'7').contains(&b),
            Self::Token => b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'),
            Self::Tilde => b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.' | b'~'),
            Self::Query => b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'%'),
        }
    }

    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "hex" => Self::Hex,
            "HEX" => Self::UpperHex,
            "xdigit" => Self::AnyHex,
            "digit" => Self::Digit,
            "alnum" => Self::Alnum,
            "lower" => Self::Lower,
            "upper" => Self::Upper,
            "alpha" => Self::Alpha,
            "b64" => Self::Base64,
            "b64u" => Self::Base64Url,
            "b32" => Self::Base32,
            "token" => Self::Token,
            "tilde" => Self::Tilde,
            "query" => Self::Query,
            _ => return None,
        })
    }

    /// The characters of the class, for tests that build examples.
    #[cfg(test)]
    pub(crate) fn members(self) -> Vec<u8> {
        (0u8..128).filter(|&b| self.contains(b)).collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Piece {
    Literal(Vec<u8>),
    Run { class: Class, min: usize, max: usize },
}

/// A parsed template.
#[derive(Clone, Debug)]
pub(crate) struct Template {
    pub(crate) pieces: Vec<Piece>,
    /// The index of the anchor among `pieces`, always a literal.
    pub(crate) anchor: usize,
}

/// Runs written as `{class:n+}` take at most this many characters.
const OPEN_MAX: usize = 4096;

impl Template {
    /// Parses a template.
    ///
    /// # Panics
    ///
    /// On a malformed template or one without a literal, which are bugs in the table of
    /// detectors and are caught by its tests.
    pub(crate) fn parse(text: &str) -> Self {
        let pieces = pieces(text);
        let anchor = (0..pieces.len())
            .filter(|&i| matches!(pieces[i], Piece::Literal(_)))
            .max_by_key(|&i| match &pieces[i] {
                // The longest literal, and the first of equally long ones.
                Piece::Literal(l) => (l.len(), usize::MAX - i),
                Piece::Run { .. } => (0, 0),
            })
            .unwrap_or_else(|| panic!("template without a literal: {text}"));
        Self { pieces, anchor }
    }
}

/// Whether all of `value` has the shape of `pieces`.
pub(crate) fn whole(pieces: &[Piece], value: &[u8]) -> bool {
    forward(pieces, value, 0, 0) == Some(value.len())
}

/// The pieces of a template, which need not have a literal.
///
/// # Panics
///
/// On a malformed template.
pub(crate) fn pieces(text: &str) -> Vec<Piece> {
    {
        let mut pieces = Vec::new();
        let mut literal = Vec::new();
        let mut rest = text;
        while let Some(open) = rest.find('{') {
            literal.extend_from_slice(&rest.as_bytes()[..open]);
            let close = rest[open..].find('}').map_or_else(|| panic!("unclosed run in {text}"), |c| open + c);
            let (name, count) = rest[open + 1..close]
                .split_once(':')
                .unwrap_or_else(|| panic!("run without count in {text}"));
            let class = Class::named(name).unwrap_or_else(|| panic!("unknown class {name} in {text}"));
            let number = |s: &str| s.parse::<usize>().unwrap_or_else(|_| panic!("bad count in {text}"));
            let (min, max) = if let Some(min) = count.strip_suffix('+') {
                (number(min), OPEN_MAX)
            } else if let Some((min, max)) = count.split_once('-') {
                (number(min), number(max))
            } else {
                (number(count), number(count))
            };
            if !literal.is_empty() {
                pieces.push(Piece::Literal(std::mem::take(&mut literal)));
            }
            pieces.push(Piece::Run { class, min, max });
            rest = &rest[close + 1..];
        }
        literal.extend_from_slice(rest.as_bytes());
        if !literal.is_empty() {
            pieces.push(Piece::Literal(literal));
        }
        pieces
    }
}

impl Template {
    /// The length of the shortest text that matches.
    pub(crate) fn min_len(&self) -> usize {
        self.pieces
            .iter()
            .map(|piece| match piece {
                Piece::Literal(l) => l.len(),
                Piece::Run { min, .. } => *min,
            })
            .sum()
    }

    pub(crate) fn anchor_text(&self) -> &[u8] {
        match &self.pieces[self.anchor] {
            Piece::Literal(l) => l,
            Piece::Run { .. } => unreachable!("the anchor is a literal"),
        }
    }

    /// The match of the template whose anchor starts at `at`, as a byte range.
    pub(crate) fn match_at(&self, text: &[u8], at: usize) -> Option<(usize, usize)> {
        let anchor = self.anchor_text();
        if text.get(at..at + anchor.len())? != anchor {
            return None;
        }
        let end = forward(&self.pieces[self.anchor + 1..], text, at + anchor.len(), 0)?;
        let start = backward(&self.pieces[..self.anchor], text, at, 0)?;
        if !self.bounded(text, start, end) {
            return None;
        }
        Some((start, end))
    }

    /// Whether the characters around a match end it: a run at an edge of the template
    /// must not be followed (or preceded) by one more of its characters, and a literal at
    /// an edge must not touch a letter or digit.
    fn bounded(&self, text: &[u8], start: usize, end: usize) -> bool {
        let before = start.checked_sub(1).map(|i| text[i]);
        let after = text.get(end).copied();
        let continues = |piece: &Piece, b: Option<u8>| match (piece, b) {
            (_, None) => false,
            (Piece::Run { class, .. }, Some(b)) => class.contains(b),
            (Piece::Literal(_), Some(b)) => b.is_ascii_alphanumeric(),
        };
        let first = &self.pieces[0];
        let last = &self.pieces[self.pieces.len() - 1];
        !continues(first, before) && !continues(last, after)
    }
}

/// Searches can only go this deep into a template; the tables never come close.
const DEPTH: usize = 16;

fn forward(pieces: &[Piece], text: &[u8], at: usize, depth: usize) -> Option<usize> {
    let Some((piece, rest)) = pieces.split_first() else { return Some(at) };
    if depth > DEPTH {
        return None;
    }
    match piece {
        Piece::Literal(literal) => {
            (text.get(at..at + literal.len())? == literal.as_slice()).then_some(())?;
            forward(rest, text, at + literal.len(), depth + 1)
        }
        Piece::Run { class, min, max } => {
            let available =
                text[at.min(text.len())..].iter().take(*max).take_while(|&&b| class.contains(b)).count();
            if available < *min {
                return None;
            }
            if rest.is_empty() {
                return Some(at + available);
            }
            (*min..=available).rev().find_map(|n| forward(rest, text, at + n, depth + 1))
        }
    }
}

fn backward(pieces: &[Piece], text: &[u8], at: usize, depth: usize) -> Option<usize> {
    let Some((piece, rest)) = pieces.split_last() else { return Some(at) };
    if depth > DEPTH {
        return None;
    }
    match piece {
        Piece::Literal(literal) => {
            let start = at.checked_sub(literal.len())?;
            (&text[start..at] == literal.as_slice()).then_some(())?;
            backward(rest, text, start, depth + 1)
        }
        Piece::Run { class, min, max } => {
            let available = text[..at].iter().rev().take(*max).take_while(|&&b| class.contains(b)).count();
            if available < *min {
                return None;
            }
            if rest.is_empty() {
                return Some(at - available);
            }
            (*min..=available).rev().find_map(|n| backward(rest, text, at - n, depth + 1))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Piece, Template};

    #[test]
    fn templates_parse_into_literals_and_runs() {
        let t = Template::parse("ab_{alnum:4}.{hex:2-3}");
        assert_eq!(t.pieces.len(), 4);
        assert_eq!(t.anchor_text(), b"ab_");
        assert!(matches!(t.pieces[3], Piece::Run { min: 2, max: 3, .. }));
    }

    #[test]
    fn matches_are_exact_and_bounded() {
        let t = Template::parse("ab_{alnum:4}");
        assert_eq!(t.match_at(b"x = ab_Zz09;", 4), Some((4, 11)));
        assert_eq!(t.match_at(b"x = ab_Zz09q", 4), None, "one character too many");
        assert_eq!(t.match_at(b"x = ab_Zz0", 4), None, "one too few");
        assert_eq!(t.match_at(b"xab_Zz09", 1), None, "a letter before the literal");
        assert_eq!(t.match_at(b"AB_Zz09", 0), None, "literals keep their case");
    }

    #[test]
    fn runs_before_the_anchor_are_matched_backwards() {
        let t = Template::parse("{digit:3}:AAx{alnum:2}");
        assert_eq!(t.anchor_text(), b":AAx");
        assert_eq!(t.match_at(b" 123:AAxyz ", 4), Some((1, 10)));
        assert_eq!(t.match_at(b"1234:AAxyz", 4), None);
    }

    #[test]
    fn runs_give_way_to_the_literal_after_them() {
        let t = Template::parse("k-{token:2-10}.end");
        assert_eq!(t.anchor_text(), b".end");
        assert_eq!(t.match_at(b"k-ab.cd.end", 7), Some((0, 11)));
    }
}
