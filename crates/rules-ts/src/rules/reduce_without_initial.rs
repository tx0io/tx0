use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ARROW_FUNCTION, CALL_EXPR, FUNCTION_EXPR, SPREAD_ELEMENT};

use super::info;
use crate::syntax::{arguments, member, recovered, unparen};

/// `totals.reduce((sum, t) => sum + t)`: without an initial value, `reduce` throws a
/// `TypeError` on an empty array, and the first element becomes the accumulator, so a
/// callback that expects a different type for it misreads the first step.
///
/// Only calls with a function literal as the single argument are reported. Code that
/// knows the array is never empty can leave the initial value out, which is why the rule
/// is strict.
pub(crate) struct ReduceWithoutInitial(RuleInfo);

impl ReduceWithoutInitial {
    pub(crate) fn new() -> Self {
        Self(info(
            "reduce-without-initial",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "`reduce` is called without an initial value and throws on an empty array",
        ))
    }
}

impl Default for ReduceWithoutInitial {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReduceWithoutInitial {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CALL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some((_, method @ ("reduce" | "reduceRight"))) = call.first_child().and_then(member) else {
                continue;
            };
            let args = arguments(call);
            let [callback] = args.as_slice() else { continue };
            let callback = unparen(*callback);
            if callback.kind() == SPREAD_ELEMENT
                || !(callback.kind() == ARROW_FUNCTION || callback.kind() == FUNCTION_EXPR)
                || recovered(call)
            {
                continue;
            }
            cx.report(call, format!("`{method}` without an initial value throws on an empty array")).emit();
        }
    }
}
