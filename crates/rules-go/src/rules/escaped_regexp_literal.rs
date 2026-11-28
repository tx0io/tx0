use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{CALL_EXPR, LITERAL, STRING};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, unparen};

/// `regexp.MustCompile("\\d+\\.\\d+")`: in a double-quoted string every backslash of the
/// pattern is written twice, which makes the pattern hard to read and easy to get wrong.
/// A raw string, `` `\d+\.\d+` ``, holds the pattern as it is.
///
/// Reported is a double-quoted literal that contains `\\` given as the pattern to
/// `Compile`, `MustCompile`, `MatchString`, `Match`, `CompilePOSIX` or `MustCompilePOSIX` of
/// `regexp`, when the pattern has no backquote or line break that a raw string could not
/// hold.
pub(crate) struct EscapedRegexpLiteral(RuleInfo);

impl EscapedRegexpLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "escaped-regexp-literal",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a regular expression is written in a quoted string with doubled backslashes",
        ))
    }
}

impl Default for EscapedRegexpLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EscapedRegexpLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"regexp") || !cx.text().contains("\\\\") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(
                called(&scopes, call),
                Some((
                    b"regexp",
                    b"Compile"
                        | b"MustCompile"
                        | b"MatchString"
                        | b"Match"
                        | b"CompilePOSIX"
                        | b"MustCompilePOSIX"
                ))
            ) {
                continue;
            }
            let Some(pattern) = arguments(call).first().map(|p| unparen(*p)) else { continue };
            let Some(token) = pattern.first_token().filter(|t| t.kind() == STRING) else { continue };
            let text = token.text();
            if pattern.kind() != LITERAL || !text.starts_with(b"\"") || !text.windows(2).any(|w| w == b"\\\\")
            {
                continue;
            }
            if text.contains(&b'`') || text.windows(2).any(|w| w == b"\\n" || w == b"\\t" || w == b"\\\"") {
                continue;
            }
            cx.report(pattern, "the pattern doubles its backslashes; a raw string holds it as it is").emit();
        }
    }
}
