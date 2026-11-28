use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.toList().toList()` makes a list and then a copy of it. One conversion gives the
/// same result.
pub(crate) struct RepeatedConversion(RuleInfo);

impl RepeatedConversion {
    pub(crate) fn new() -> Self {
        Self(info(
            "repeated-conversion",
            Tier::Recommended,
            Level::Warning,
            &["smell", "performance"],
            "a collection is converted twice in a row with the same function, which copies the copy",
        ))
    }
}

impl Default for RepeatedConversion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RepeatedConversion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            let Some(name) = call.name() else { continue };
            if !matches!(
                name,
                "toList"
                    | "toSet"
                    | "toMutableList"
                    | "toMutableSet"
                    | "toMap"
                    | "toTypedArray"
                    | "toSortedSet"
            ) || call.arg_count() != 0
                || !call.lambdas().is_empty()
                || call.callee.kind() != DOT_EXPR
            {
                continue;
            }
            let Some(inner) = call.receiver().and_then(Call::of) else { continue };
            if inner.name() != Some(name) || inner.arg_count() != 0 || !inner.lambdas().is_empty() {
                continue;
            }
            cx.report(node, format!("`{name}()` is applied to the result of `{name}()`"))
                .fix(
                    Applicability::Safe,
                    "convert once",
                    vec![tx0_rule::replace(node, text(inner.node).to_owned())],
                )
                .emit();
        }
    }
}
