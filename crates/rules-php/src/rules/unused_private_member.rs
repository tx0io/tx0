//! What the rules about unused private members share: the names a class mentions.

use tx0_php::kind::{ARROW, COLON2, IDENT, METHOD_DECL, NULLSAFE_ARROW, STRING, STRING_FRAGMENT, VAR_NAME};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use crate::syntax::declared_name;

/// The names a class body mentions as members or in strings, lowercase for methods.
pub(crate) struct Mentions {
    /// Names after `->`, `?->` and `::`, as written, and variables after `::`.
    members: Vec<String>,
    /// The text of every string in the class.
    strings: String,
    /// Whether the class has a method that catches calls or accesses by name.
    pub(crate) magic: bool,
}

impl Mentions {
    pub(crate) fn of(class: SyntaxNode<'_>) -> Self {
        let mut members = Vec::new();
        let mut strings = String::new();
        let mut previous: Option<SyntaxToken<'_>> = None;
        for token in class.tokens() {
            match token.kind() {
                STRING | STRING_FRAGMENT => {
                    strings.push_str(&String::from_utf8_lossy(token.text()));
                    strings.push('\n');
                }
                VAR_NAME if previous.is_some_and(|p| p.kind() == COLON2) => {
                    members.push(
                        String::from_utf8_lossy(token.text().get(1..).unwrap_or_default()).into_owned(),
                    );
                }
                kind if previous.is_some_and(|p| matches!(p.kind(), ARROW | NULLSAFE_ARROW | COLON2))
                    && (kind == IDENT || tx0_php::kind::KEYWORDS.contains(kind)) =>
                {
                    members.push(String::from_utf8_lossy(token.text()).into_owned());
                }
                _ => {}
            }
            previous = Some(token);
        }
        let magic = class.descendants().filter(|n| n.kind() == METHOD_DECL).any(|m| {
            declared_name(m).is_some_and(|n| {
                let t = n.text().to_ascii_lowercase();
                matches!(
                    t.as_slice(),
                    b"__call" | b"__callstatic" | b"__get" | b"__set" | b"__isset" | b"__unset"
                )
            })
        });
        Self { members, strings, magic }
    }

    /// Whether `name` is used as a method: after `->` or `::`, compared without case, or
    /// in a string, as callbacks name methods.
    pub(crate) fn method(&self, name: &str) -> bool {
        self.members.iter().any(|m| m.eq_ignore_ascii_case(name)) || self.in_strings(name)
    }

    /// Whether `name` is used as a property: after `->`, as `::$name`, or in a string.
    pub(crate) fn property(&self, name: &str) -> bool {
        self.members.iter().any(|m| m == name) || self.in_strings(name)
    }

    fn in_strings(&self, name: &str) -> bool {
        self.strings.match_indices(name).any(|(at, _)| {
            let before = self.strings[..at].chars().next_back();
            let after = self.strings[at + name.len()..].chars().next();
            let word = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
            !word(before) && !word(after)
        })
    }
}
