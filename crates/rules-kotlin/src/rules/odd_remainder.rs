use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// The remainder takes the sign of the dividend, so `-3 % 2` is `-1` and `x % 2 == 1` misses
/// every negative odd number. `x % 2 != 0` tests oddness for all integers.
pub(crate) struct OddRemainder(RuleInfo);

impl OddRemainder {
    pub(crate) fn new() -> Self {
        Self(info(
            "odd-check-with-remainder",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`x % 2 == 1` is false for negative odd numbers, whose remainder is -1",
        ))
    }
}

impl Default for OddRemainder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OddRemainder {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            if !matches!(op.kind(), EQ2 | NEQ) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let remainder = |e: SyntaxNode<'_>| {
                let e = unparen(e);
                e.kind() == BINARY_EXPR
                    && operator(e).is_some_and(|o| o.kind() == PERCENT)
                    && operands(e).is_some_and(|(_, divisor)| int_value(divisor) == Some(2))
            };
            let odd = (remainder(left) && int_value(right) == Some(1))
                || (remainder(right) && int_value(left) == Some(1));
            if !odd {
                continue;
            }
            cx.report(node, "the remainder of a negative odd number is -1, not 1")
                .note("compare with 0 instead: `x % 2 != 0`")
                .emit();
        }
    }
}
