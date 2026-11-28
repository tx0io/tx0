use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::CONDITIONAL_EXPR;

use super::info;
use crate::syntax::{may_vary, operation, same_tokens, unparen};

/// `a < b ? a : b` picks the smaller of two values, which `Math.min(a, b)` names. Written
/// out, the reader has to check that the operands are repeated in the right order to tell
/// a minimum from a maximum.
///
/// Reported are conditional expressions whose condition compares two operands with `<`,
/// `<=`, `>` or `>=` and whose outcomes are those same operands, without effects. There is
/// no fix, since `Math.min` and `Math.max` differ from the comparison for `NaN` and mixed
/// types.
pub(crate) struct MinMaxTernary(RuleInfo);

impl MinMaxTernary {
    pub(crate) fn new() -> Self {
        Self(info(
            "min-max-ternary",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a conditional expression picks the smaller or larger of two values by hand",
        ))
    }
}

impl Default for MinMaxTernary {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MinMaxTernary {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let parts: Vec<_> = expr.children().collect();
            let [condition, yes, no] = parts.as_slice() else { continue };
            let Some(op) = operation(unparen(*condition)) else { continue };
            let less = match op.operator {
                "<" | "<=" => true,
                ">" | ">=" => false,
                _ => continue,
            };
            let (left, right, yes, no) = (unparen(op.left), unparen(op.right), unparen(*yes), unparen(*no));
            if [left, right].iter().any(|n| may_vary(*n)) {
                continue;
            }
            let picks_left_first = same_tokens(yes, left) && same_tokens(no, right);
            let picks_right_first = same_tokens(yes, right) && same_tokens(no, left);
            if !picks_left_first && !picks_right_first {
                continue;
            }
            let minimum = less == picks_left_first;
            let name = if minimum { "Math.min" } else { "Math.max" };
            cx.report(
                expr,
                format!(
                    "this picks the {} of two values; `{name}` names it",
                    if minimum { "smaller" } else { "larger" }
                ),
            )
            .emit();
        }
    }
}
