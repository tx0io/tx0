use tx0_c::kind::{CHAR_LITERAL, LITERAL, STRING_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `"C:\data\new"` or `'\e'`: an escape that is not one of the standard's is undefined;
/// compilers keep the character after the backslash, drop the backslash or take it as an
/// extension, and `\d` in a path or a regular expression rarely means what it shows.
/// `\e`, which GCC and Clang accept for the escape character, is left alone.
pub(crate) struct UnknownEscapeSequence(RuleInfo);

impl UnknownEscapeSequence {
    pub(crate) fn new() -> Self {
        Self(info(
            "unknown-escape-sequence",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a string or character literal holds a backslash escape that the standard does not define",
        ))
    }
}

impl Default for UnknownEscapeSequence {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnknownEscapeSequence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let found: Vec<_> = cx
            .nodes_of(LITERAL)
            .filter_map(|l| {
                l.first_token()
                    .filter(|t| t.kind() == STRING_LITERAL || t.kind() == CHAR_LITERAL)
                    .map(|t| (l, t))
            })
            .filter(|(_, t)| t.text().contains(&b'\\'))
            .collect();
        for (literal, token) in found {
            let text = token.text();
            let mut i = 0;
            let mut bad = None;
            while i + 1 < text.len() {
                if text[i] == b'\\' {
                    let next = text[i + 1];
                    // `\e` for escape is a common extension.
                    if !b"'\"?\\abfnrtvxuUe01234567\n\r".contains(&next) {
                        bad = Some(next);
                        break;
                    }
                    i += 2;
                    continue;
                }
                i += 1;
            }
            let Some(character) = bad else { continue };
            let shown = char::from(character);
            cx.report(literal, format!("`\\{shown}` is not an escape the standard defines")).emit();
        }
    }
}
