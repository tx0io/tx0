use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `BigDecimal.equals` treats 2.0 and 2.00 as different numbers because their scales differ,
/// so `amount == BigDecimal.ZERO` is false for an amount of 0.00. `compareTo` compares the
/// values. Reported when one side is a `BigDecimal` constant or constructor call.
pub(crate) struct DecimalEquality(RuleInfo);

impl DecimalEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "decimal-equality-with-scale",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`==` on a `BigDecimal` treats 2.0 and 2.00 as different values",
        ))
    }
}

impl Default for DecimalEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DecimalEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            if operator(node).is_none_or(|op| !matches!(op.kind(), EQ2 | NEQ)) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            if decimal(left) || decimal(right) {
                report(cx, node);
            }
        }
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("equals") || call.arg_count() != 1 {
                continue;
            }
            if call.receiver().is_some_and(decimal) || call.args().first().is_some_and(|a| decimal(*a)) {
                report(cx, node);
            }
        }
    }
}

/// `BigDecimal.ZERO`, `ONE`, `TEN`, or `BigDecimal(...)`.
fn decimal(node: tx0_syntax::SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    ["BigDecimal.ZERO", "BigDecimal.ONE", "BigDecimal.TEN"].iter().any(|n| names(node, n))
        || Call::of(node).is_some_and(|c| c.callee.kind() == NAME_REF && c.name() == Some("BigDecimal"))
}

fn report(cx: &mut Context<'_>, node: tx0_syntax::SyntaxNode<'_>) {
    cx.report(node, "`BigDecimal` equality also compares the scale, so 0.0 and 0.00 differ")
        .note("use `compareTo(...) == 0` to compare the values")
        .emit();
}
