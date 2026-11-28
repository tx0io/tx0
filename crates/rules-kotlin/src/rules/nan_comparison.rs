use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `x == Double.NaN` is always false and `x != Double.NaN` always true, since NaN compares
/// unequal to every value, NaN included; `<` and `>` are false too. `x.isNaN()` tests for it.
pub(crate) struct NanComparison(RuleInfo);

impl NanComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "compared-with-nan",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a value is compared with `NaN`, which equals nothing, itself included",
        ))
    }
}

impl Default for NanComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NanComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(node) else { continue };
            if !matches!(op.kind(), EQ2 | NEQ | EQ3 | NEQ2 | LT | GT | LT_EQ | GT_EQ) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let nan =
                |e: SyntaxNode<'_>| ["Double.NaN", "Float.NaN"].into_iter().find(|n| names(unparen(e), n));
            let Some(constant) = nan(left).or_else(|| nan(right)) else { continue };
            let outcome = if matches!(op.kind(), NEQ | NEQ2) { "true" } else { "false" };
            cx.report(node, format!("comparing with `{constant}` is always {outcome}"))
                .note("use `isNaN()` to test for NaN")
                .emit();
        }
    }
}
