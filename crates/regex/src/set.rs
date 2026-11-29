//! Sets of characters over ASCII, as bits of a `u128`.
//!
//! The analysis only ever builds inputs from printable ASCII, so a set needs to be exact
//! there and nowhere else: what a class matches beyond ASCII cannot change how an input of
//! ASCII characters is matched.

use crate::Dialect;
use crate::tree::{Item, Node};

/// A set of ASCII characters.
pub(crate) type Set = u128;

pub(crate) const ALL: Set = u128::MAX;

/// The characters an input is built from, in the order they are preferred: letters and
/// digits first, so that inputs read well.
pub(crate) const PRINTABLE: Set = {
    let mut s = 0u128;
    let mut c = 0x20;
    while c < 0x7f {
        s |= 1 << c;
        c += 1;
    }
    s
};

pub(crate) fn of_char(c: char) -> Set {
    let c = c as u32;
    if c < 128 { 1 << c } else { 0 }
}

fn range(a: u32, b: u32) -> Set {
    let mut s = 0;
    for c in a..=b.min(127) {
        s |= 1u128 << c;
    }
    s
}

const fn bits(chars: &[u8]) -> Set {
    let mut s = 0u128;
    let mut i = 0;
    while i < chars.len() {
        s |= 1 << chars[i];
        i += 1;
    }
    s
}

fn digit() -> Set {
    range(0x30, 0x39)
}

fn upper() -> Set {
    range(0x41, 0x5a)
}

fn lower() -> Set {
    range(0x61, 0x7a)
}

fn word() -> Set {
    digit() | upper() | lower() | of_char('_')
}

fn space(dialect: Dialect) -> Set {
    let base = bits(b" \t\n\x0b\x0c\r");
    // Python's `str.isspace`, which `\s` follows for text, holds the separators 0x1c-0x1f.
    if dialect == Dialect::Python { base | range(0x1c, 0x1f) } else { base }
}

fn punct() -> Set {
    bits(b"!\"#$%&'()*+,-./:;<=>?@[\\]^_`{|}~")
}

/// What `.` matches: every character but the line terminators.
pub(crate) fn any(dialect: Dialect, dot_all: bool) -> Set {
    if dot_all {
        return ALL;
    }
    let mut s = ALL & !of_char('\n');
    if matches!(dialect, Dialect::Java | Dialect::JavaScript { .. }) {
        s &= !of_char('\r');
    }
    s
}

/// A predefined class by its text, as `\d` or `\p{Lu}`, or `None` when it is not known.
pub(crate) fn named(name: &str, dialect: Dialect) -> Option<Set> {
    let (negated, body) = if let Some(rest) = name.strip_prefix("\\P") {
        (true, rest)
    } else if let Some(rest) = name.strip_prefix("\\p") {
        (false, rest)
    } else {
        let s = match name {
            "\\d" => digit(),
            "\\D" => !digit(),
            "\\w" => word(),
            "\\W" => !word(),
            "\\s" => space(dialect),
            "\\S" => !space(dialect),
            "\\h" => bits(b" \t"),
            "\\H" => !bits(b" \t"),
            "\\v" => bits(b"\n\x0b\x0c\r"),
            "\\V" => !bits(b"\n\x0b\x0c\r"),
            "\\N" => !of_char('\n'),
            _ => return None,
        };
        return Some(s);
    };
    let body = body.trim_start_matches('{').trim_end_matches('}');
    let (body, negated) = match body.strip_prefix('^') {
        Some(rest) => (rest, !negated),
        None => (body, negated),
    };
    let body = body.strip_prefix("Is").filter(|_| dialect == Dialect::Java).unwrap_or(body);
    let body = body.strip_prefix("gc=").or_else(|| body.strip_prefix("General_Category=")).unwrap_or(body);
    let s = match body {
        "L" | "Letter" | "Alpha" | "Alphabetic" | "L&" | "LC" | "javaLetter" => upper() | lower(),
        "Lu" | "Upper" | "Uppercase" | "Uppercase_Letter" | "javaUpperCase" => upper(),
        "Ll" | "Lower" | "Lowercase" | "Lowercase_Letter" | "javaLowerCase" => lower(),
        "N" | "Nd" | "Digit" | "Number" | "Decimal_Number" | "javaDigit" => digit(),
        "Alnum" | "javaLetterOrDigit" => upper() | lower() | digit(),
        "Punct" => punct(),
        "P" | "Punctuation" => bits(b"!\"#%&'()*,-./:;?@[\\]_{}"),
        "S" | "Symbol" => bits(b"$+<=>^`|~"),
        "Space" | "White_Space" | "javaWhitespace" => bits(b" \t\n\x0b\x0c\r") | range(0x1c, 0x1f),
        "Blank" => bits(b" \t"),
        "XDigit" => digit() | range(0x41, 0x46) | range(0x61, 0x66),
        "ASCII" | "InBasic_Latin" | "InBasicLatin" | "Any" => ALL,
        "Cntrl" | "Cc" => range(0, 0x1f) | of_char('\u{7f}'),
        "Graph" => range(0x21, 0x7e),
        "Print" => range(0x20, 0x7e),
        "Zs" => of_char(' '),
        _ => return None,
    };
    Some(if negated { !s } else { s })
}

/// Adds the other case of every ASCII letter.
pub(crate) fn fold(s: Set) -> Set {
    let up = (s >> 0x20) & upper();
    let down = (s << 0x20) & lower();
    s | up | down
}

/// The set a node that matches one character matches, or `None` for other nodes and for
/// classes this crate cannot describe exactly.
pub(crate) fn of_node(node: &Node, dialect: Dialect, ignore_case: bool, dot_all: bool) -> Option<Set> {
    let s = match node {
        Node::Char(c) => of_char(*c),
        Node::Any => return Some(any(dialect, dot_all)),
        Node::Set(name) => named(name, dialect)?,
        Node::Class(negated, items, false) => {
            let mut s = 0;
            for item in items {
                s |= match item {
                    Item::Char(c) => of_char(*c),
                    Item::Range(a, b) => {
                        if *a as u32 > 127 {
                            0
                        } else {
                            range(*a as u32, *b as u32)
                        }
                    }
                    Item::Set(name) => named(name, dialect)?,
                };
            }
            let s = if ignore_case { fold(s) } else { s };
            return Some(if *negated { !s } else { s });
        }
        _ => return None,
    };
    Some(if ignore_case { fold(s) } else { s })
}

/// The character of a set that an input should use: a letter or digit if there is one,
/// then other printable characters; never a line terminator or control character.
pub(crate) fn pick(s: Set) -> Option<char> {
    let s = s & PRINTABLE;
    if s == 0 {
        return None;
    }
    for group in [lower(), digit(), upper(), PRINTABLE & !of_char(' '), of_char(' ')] {
        let hit = s & group;
        if hit != 0 {
            return char::from_u32(hit.trailing_zeros());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::{fold, named, of_char, pick};
    use crate::Dialect;

    #[test]
    fn folds_letters_only() {
        assert_eq!(fold(of_char('a')), of_char('a') | of_char('A'));
        assert_eq!(fold(of_char('1')), of_char('1'));
        assert_eq!(fold(of_char('Z')), of_char('z') | of_char('Z'));
    }

    #[test]
    fn named_classes() {
        let d = named("\\d", Dialect::Java).unwrap_or(0);
        assert_eq!(pick(d), Some('0'));
        assert_eq!(named("\\p{Lu}", Dialect::Java), named("\\p{IsUppercase}", Dialect::Java));
        assert!(named("\\p{InGreek}", Dialect::Java).is_none());
        assert_eq!(pick(named("\\S", Dialect::Java).unwrap_or(0)), Some('a'));
    }
}
