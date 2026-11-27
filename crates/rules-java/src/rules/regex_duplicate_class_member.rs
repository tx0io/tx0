use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::regex::{Item, Node, sites, walk};
use crate::scope::Scopes;

/// `[a-zA-Z_0-9.-_]` looks like a list but `.-_` is a range that also covers the digits
/// and upper case letters, and `[\w_]` repeats the underscore that `\w` holds. A character
/// listed twice changes nothing, and is often the sign of a range that was meant as three
/// characters, or of a different character that was meant.
///
/// Reported is a class, without intersections or nested classes, in which a character is
/// listed twice, falls in a range that is also listed, or belongs to a listed `\d`, `\w` or
/// `\s`. Patterns that ignore case are left alone.
pub(crate) struct RegexDuplicateClassMember(RuleInfo);

impl RegexDuplicateClassMember {
    pub(crate) fn new() -> Self {
        Self(info(
            "regex-duplicate-class-member",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a bracket expression in a pattern names one character more than once",
        ))
    }
}

impl Default for RegexDuplicateClassMember {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RegexDuplicateClassMember {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for site in sites(cx, &scopes) {
            let Ok(root) = &site.parsed else { continue };
            if !site.flags_known() || site.has_flag("CASE_INSENSITIVE", 'i') {
                continue;
            }
            let mut duplicate = None;
            walk(root, &mut |node, _| {
                if let Node::Class(_, list, false) = node
                    && duplicate.is_none()
                {
                    duplicate = repeated(list);
                }
            });
            if let Some(c) = duplicate {
                found.push((
                    site.node,
                    format!(
                        "a class of this regular expression lists `{}` more than once",
                        c.escape_default()
                    ),
                ));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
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
            Item::Range(a, b) if u32::from(*b) - u32::from(*a) < 256 => (*a..=*b).collect(),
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
