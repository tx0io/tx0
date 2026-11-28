use tx0_cpp::kind::LITERAL;
use tx0_diagnostics::{Applicability, Edit, Span};

use crate::cxx::{member_calls, string_variable};
use crate::scope::Scopes;
use crate::syntax::unparen;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `s.find("x")` searches for a substring, which costs more than `s.find('x')`, the search for a
/// character. The fix passes the character.
pub(crate) struct FindWithOneCharacterString(RuleInfo);

impl FindWithOneCharacterString {
    pub(crate) fn new() -> Self {
        Self(info(
            "find-with-one-character-string",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "a string is searched for a string literal of one character, where the character itself is faster",
        ))
    }
}

impl Default for FindWithOneCharacterString {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FindWithOneCharacterString {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"find", b"rfind", b"find_first_of", b"find_last_of"]);
        if calls.is_empty() {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in calls {
            let Some(arguments) = call.arguments() else { continue };
            let Some(first) = arguments.first().map(|a| unparen(*a)) else { continue };
            if first.kind() != LITERAL || !string_variable(cx, &scopes, call.object) {
                continue;
            }
            let text = first.text();
            let Some(inner) = text.strip_prefix(b"\"").and_then(|t| t.strip_suffix(b"\"")) else { continue };
            let character = match inner {
                [b'\''] => "'\\''".to_owned(),
                [c] if c.is_ascii_graphic() || *c == b' ' => format!("'{}'", *c as char),
                [b'\\', e] if matches!(e, b'n' | b't' | b'r' | b'0' | b'\\' | b'"') => {
                    format!("'\\{}'", *e as char)
                }
                _ => continue,
            };
            let range = first.text_range();
            cx.report(first, format!("search for the character {character} rather than a string of one"))
                .fix(
                    Applicability::Safe,
                    format!("pass {character}"),
                    vec![Edit { span: Span::new(range.start, range.end), replacement: character.clone() }],
                )
                .emit();
        }
    }
}
