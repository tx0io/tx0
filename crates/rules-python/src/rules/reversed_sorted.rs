use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{builtin_callee, only_argument};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// `sorted(..., reverse=True)` gives the descending order directly as a list, and keeps equal
/// elements in their original order, which `reversed(sorted(...))` does not.
pub(crate) struct ReversedSorted(RuleInfo);

impl ReversedSorted {
    pub(crate) fn new() -> Self {
        Self(info(
            "reversed-sorted",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "`reversed(sorted(x))` sorts and then walks backwards, where `sorted(x, reverse=True)` gives the list in that order",
        ))
    }
}

impl Default for ReversedSorted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReversedSorted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("reversed(sorted(") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if crate::api::callee_last(call) != Some(b"reversed") {
                continue;
            }
            let Some(inner) = only_argument(call).map(unparen).filter(|a| a.kind() == CALL_EXPR) else {
                continue;
            };
            if crate::api::keyword(inner, b"reverse").is_some() {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if builtin_callee(scopes, call) == Some("reversed")
                && builtin_callee(scopes, inner) == Some("sorted")
            {
                cx.report(call, "`sorted(..., reverse=True)` gives this order directly").emit();
            }
        }
    }
}
