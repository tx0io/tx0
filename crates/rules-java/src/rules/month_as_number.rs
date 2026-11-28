use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::BINARY_EXPR;

use crate::syntax::{Call, operation, unparen};

/// `date.getMonthValue() == 3` makes the reader count months, and whether January is 0 or
/// 1. `date.getMonth() == Month.MARCH` names it.
///
/// Reported is a comparison of `getMonthValue()`, or of `getValue()` of `getDayOfWeek()`,
/// with an integer literal.
pub(crate) struct MonthAsNumber(RuleInfo);

impl MonthAsNumber {
    pub(crate) fn new() -> Self {
        Self(info(
            "month-as-number",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a month or day of the week is compared with a number, where the `Month` and `DayOfWeek` constants say which one is meant",
        ))
    }
}

impl Default for MonthAsNumber {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MonthAsNumber {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "==" | "!=") {
                continue;
            }
            let numbered = |n: tx0_syntax::SyntaxNode<'_>| {
                Call::of(unparen(n)).is_some_and(|c| {
                    c.arg_count() == 0
                        && (c.named("getMonthValue")
                            || (c.named("getValue")
                                && c.receiver
                                    .map(unparen)
                                    .and_then(Call::of)
                                    .is_some_and(|r| r.named("getDayOfWeek"))))
                })
            };
            let literal = |n: tx0_syntax::SyntaxNode<'_>| super::facts::int_value(n).is_some();
            if (numbered(op.left) && literal(op.right)) || (numbered(op.right) && literal(op.left)) {
                found.push(expr);
            }
        }
        for expr in found {
            cx.report(expr, "a `Month` or `DayOfWeek` constant would name this value").emit();
        }
    }
}
