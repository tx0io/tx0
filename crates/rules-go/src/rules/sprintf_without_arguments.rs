use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{CALL_EXPR, LITERAL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::{self, Scopes};
use crate::syntax::{arguments, called, spreads, unparen};

/// `fmt.Sprintf("ready")` formats a string that has no verbs, with nothing to format, so
/// it returns the string as it is, after a pass over it at run time. The literal says the
/// same.
///
/// Reported are calls of `fmt.Sprintf` and `fmt.Sprint` with a single string literal that
/// contains no `%`. The fix replaces the call with the literal, and is safe.
pub(crate) struct SprintfWithoutArguments(RuleInfo);

impl SprintfWithoutArguments {
    pub(crate) fn new() -> Self {
        Self(info(
            "sprintf-without-arguments",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a constant string is formatted without arguments, which gives the string itself",
        ))
    }
}

impl Default for SprintfWithoutArguments {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SprintfWithoutArguments {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !scope::imports(cx.tree(), b"fmt") || !cx.text().contains("Sprint") {
            return;
        }
        let scopes = Scopes::of(cx);
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(called(&scopes, call), Some((b"fmt", b"Sprintf" | b"Sprint"))) || spreads(call) {
                continue;
            }
            let [text] = arguments(call)[..] else { continue };
            let text = unparen(text);
            if text.kind() != LITERAL || text.first_token().is_none_or(|t| t.kind() != tx0_go::kind::STRING) {
                continue;
            }
            if text.text().contains(&b'%') {
                continue;
            }
            let range = call.text_range();
            let replacement = cx.text_of(text).to_owned();
            cx.report(call, "the call returns the literal unchanged")
                .fix(
                    Applicability::Safe,
                    "use the literal",
                    vec![Edit { span: Span::new(range.start, range.end), replacement }],
                )
                .emit();
        }
    }
}
