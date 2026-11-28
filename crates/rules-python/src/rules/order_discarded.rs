use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::CALL_EXPR;
use tx0_rule::{Context, Rule};

use crate::api::{builtin_callee, only_argument};
use crate::scope::Scopes;
use crate::syntax::unparen;

use super::info;

/// `set(sorted(x))` sorts for nothing, as a set has no order; `sorted(reversed(x))` and
/// `set(reversed(x))` reverse for nothing for the same reason. The inner call can go.
pub(crate) struct OrderDiscarded(RuleInfo);

impl OrderDiscarded {
    pub(crate) fn new() -> Self {
        Self(info(
            "order-discarded",
            Tier::Strict,
            Level::Note,
            &["performance"],
            "an iterable is sorted or reversed and then passed to `set` or `sorted`, which ignore the order it was given",
        ))
    }
}

impl Default for OrderDiscarded {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OrderDiscarded {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut scopes = None;
        for call in cx.nodes_of(CALL_EXPR) {
            if !matches!(crate::api::callee_last(call), Some(b"set" | b"sorted" | b"frozenset")) {
                continue;
            }
            let Some(inner) = crate::api::Args::of(call)
                .and_then(|a| a.positional.first().copied())
                .map(unparen)
                .filter(|a| a.kind() == CALL_EXPR)
            else {
                continue;
            };
            if !matches!(crate::api::callee_last(inner), Some(b"sorted" | b"reversed"))
                || only_argument(inner).is_none() && crate::api::callee_last(inner) == Some(b"reversed")
            {
                continue;
            }
            let scopes = scopes.get_or_insert_with(|| Scopes::of(cx));
            let (Some(outer), Some(inner_name)) =
                (builtin_callee(scopes, call), builtin_callee(scopes, inner))
            else {
                continue;
            };
            let pointless =
                matches!(outer, "set" | "frozenset") || outer == "sorted" && inner_name == "reversed";
            if pointless {
                cx.report(inner, format!("`{outer}` ignores the order that `{inner_name}` produces")).emit();
            }
        }
    }
}
