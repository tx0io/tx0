use tx0_rule::Context;

use super::regex::{Item, Node, report_each, walk};

rule! {
    /// `preg_match('/^[a-zA-Z_0-9.-_]+$/', $name)` looks like a list, but `.-_` is a range
    /// that also covers the digits and the upper case letters, and `[\w_]` repeats the
    /// underscore that `\w` holds. A character listed twice changes nothing, and is often
    /// the sign of a range that was meant as three characters, or of another character that
    /// was meant.
    ///
    /// Reported is a class, without nested classes, in which a character is listed twice,
    /// falls in a range that is also listed, or belongs to a listed `\d`, `\w` or `\s`.
    /// Patterns that ignore case are left alone.
    RegexDuplicateClassMember,
    "regex-duplicate-class-member",
    Strict,
    Warning,
    ["smell"],
    "a bracket expression in a pattern names one character more than once",
}

/// A character that a class lists more than once.
fn repeated(list: &[Item]) -> Option<char> {
    let covers = |item: &Item, c: char| match item {
        Item::Char(x) => *x == c,
        Item::Range(a, b) => (*a..=*b).contains(&c),
        Item::Set(name) => match name.as_str() {
            "\\d" => c.is_ascii_digit(),
            "\\w" => c.is_ascii_alphanumeric() || c == '_',
            "\\s" => matches!(c, ' ' | '\t' | '\n' | '\u{b}' | '\u{c}' | '\r'),
            _ => false,
        },
    };
    for (i, item) in list.iter().enumerate() {
        let chars: Vec<char> = match item {
            Item::Char(c) => vec![*c],
            Item::Range(a, b) if u32::from(*b).saturating_sub(u32::from(*a)) < 256 => (*a..=*b).collect(),
            _ => continue,
        };
        for c in chars {
            if list.iter().enumerate().any(|(j, other)| j != i && covers(other, c)) {
                return Some(c);
            }
        }
    }
    None
}

fn check(cx: &mut Context<'_>) {
    report_each(cx, |site, root| {
        if site.has('i') {
            return None;
        }
        let mut duplicate = None;
        walk(root, &mut |node, _| {
            if let Node::Class(_, list, false) = node
                && duplicate.is_none()
            {
                duplicate = repeated(list);
            }
        });
        duplicate.map(|c| {
            format!("a class of this regular expression lists `{}` more than once", c.escape_default())
        })
    });
}
