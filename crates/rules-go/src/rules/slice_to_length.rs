use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_go::kind::{COLON, SLICE_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::{arguments, is_builtin_call, may_vary, same_tokens, unparen};

/// `s[i:len(s)]`: the upper bound of a slice expression defaults to the length, so
/// `s[i:]` says the same with less to read and nothing to get wrong.
///
/// Reported are two-index slice expressions whose upper bound is `len` of the sliced
/// expression, which must have no calls. The fix removes the bound, which keeps what the
/// expression does, so it is safe.
pub(crate) struct SliceToLength(RuleInfo);

impl SliceToLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "slice-to-length",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a slice expression gives the length as its upper bound, which is the default",
        ))
    }
}

impl Default for SliceToLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SliceToLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SLICE_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(SLICE_EXPR) {
            if expr.child_tokens().filter(|t| t.kind() == COLON).count() != 1 {
                continue;
            }
            let Some(sliced) = expr.first_child() else { continue };
            let Some(high) = expr.children().last().filter(|h| *h != sliced) else { continue };
            let colon = expr.child_tokens().find(|t| t.kind() == COLON);
            let Some(colon) = colon.filter(|c| c.text_range().end <= high.text_range().start) else {
                continue;
            };
            let high = unparen(high);
            if !is_builtin_call(&scopes, high, "len") || may_vary(sliced) {
                continue;
            }
            let args = arguments(high);
            let [of] = args.as_slice() else { continue };
            if !same_tokens(*of, unparen(sliced)) {
                continue;
            }
            let span = Span::new(colon.text_range().end, high.text_range().end);
            cx.report(high, "the upper bound is the length, which is the default")
                .fix(Applicability::Safe, "remove the bound", vec![Edit { span, replacement: String::new() }])
                .emit();
        }
    }
}
