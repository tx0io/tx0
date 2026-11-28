use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CALL_EXPR, GENERATOR_EXPR, SET_COMP, SET_EXPR};
use tx0_rule::{Context, Rule};

use crate::api::{builtin_callee, only_argument};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// `reversed` needs a sequence or an object with `__reversed__`. Sets and generator
/// expressions are neither, so `reversed({1, 2})` and `reversed(x for x in xs)` fail when they
/// run; `sorted(..., reverse=True)` or a list gives an order.
pub(crate) struct ReversedUnordered(RuleInfo);

impl ReversedUnordered {
    pub(crate) fn new() -> Self {
        Self(info(
            "reversed-unordered",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`reversed` is given a set or a generator, which have no order to reverse and make it raise `TypeError`",
        ))
    }
}

impl Default for ReversedUnordered {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReversedUnordered {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("reversed(") {
            return;
        }
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if crate::api::callee_last(call) != Some(b"reversed") {
                continue;
            }
            let Some(arg) = only_argument(call).map(unparen) else { continue };
            let unordered = [SET_EXPR, SET_COMP, GENERATOR_EXPR].contains(&arg.kind())
                || arg.kind() == CALL_EXPR
                    && matches!(crate::api::callee_last(arg), Some(b"set" | b"frozenset"));
            if !unordered {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            if builtin_callee(scopes, call) == Some("reversed") {
                cx.report(arg, "this has no order, and `reversed` raises `TypeError` on it").emit();
            }
        }
    }
}
