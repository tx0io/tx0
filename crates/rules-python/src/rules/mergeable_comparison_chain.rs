use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{AND_KW, BINARY_EXPR, COMPARE_EXPR, GT, GT_EQ, LT, LT_EQ};
use tx0_rule::{Context, Rule};

use crate::syntax::{may_vary, same_tokens, unparen};

use super::info;

/// Python chains comparisons: `low <= x and x < high` is `low <= x < high`, which evaluates `x`
/// once and reads like the mathematical notation.
pub(crate) struct MergeableComparisonChain(RuleInfo);

impl MergeableComparisonChain {
    pub(crate) fn new() -> Self {
        Self(info(
            "mergeable-comparison-chain",
            Tier::Strict,
            Level::Note,
            &["style"],
            "two comparisons joined with `and` share a middle operand, as in `a < b and b < c`, which `a < b < c` writes once",
        ))
    }
}

impl Default for MergeableComparisonChain {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MergeableComparisonChain {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains(" and ") {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !expr.child_tokens().any(|t| t.kind() == AND_KW) {
                continue;
            }
            let parts: Vec<_> = expr.children().map(unparen).collect();
            let [a, b] = parts.as_slice() else { continue };
            if a.kind() != COMPARE_EXPR || b.kind() != COMPARE_EXPR {
                continue;
            }
            let ordering = |c: tx0_syntax::SyntaxNode<'_>| {
                let ops: Vec<_> = c.child_tokens().map(tx0_syntax::SyntaxToken::kind).collect();
                ops.len() == 1 && [LT, LT_EQ, GT, GT_EQ].contains(&ops[0])
            };
            if !ordering(*a) || !ordering(*b) {
                continue;
            }
            let (Some(left_right), Some(right_left)) = (a.children().nth(1), b.children().next()) else {
                continue;
            };
            if same_tokens(left_right, right_left) && !may_vary(left_right) {
                cx.report(expr, "the shared operand can be written once in a chained comparison").emit();
            }
        }
    }
}
