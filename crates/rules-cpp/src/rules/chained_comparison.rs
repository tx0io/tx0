use tx0_cpp::kind::{BINARY_EXPR, GT, GT_EQ, LT, LT_EQ};

use crate::syntax::operation;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `a < b < c` is `(a < b) < c`: the first comparison gives `false` or `true`, 0 or 1, which is
/// then compared with `c`. The mathematical meaning is `a < b && b < c`.
pub(crate) struct ChainedComparison(RuleInfo);

impl ChainedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "chained-comparison",
            Tier::Default,
            Level::Error,
            &["bug"],
            "relational comparisons are chained, as in `a < b < c`, which compares the `bool` result of the first with the third",
        ))
    }
}

impl Default for ChainedComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ChainedComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let rising = |k| k == LT || k == LT_EQ;
        let falling = |k| k == GT || k == GT_EQ;
        let simple = |n: tx0_syntax::SyntaxNode<'_>| {
            [tx0_cpp::kind::NAME_REF, tx0_cpp::kind::LITERAL].contains(&crate::syntax::unparen(n).kind())
        };
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let Some(inner) = operation(op.left).filter(|_| op.left.kind() == BINARY_EXPR) else { continue };
            // Both comparisons point the same way, as in `a < b < c`; mixed directions, as in
            // `a < b > c`, are more often template arguments the parser could not tell apart.
            let same_way =
                (rising(op.op()) && rising(inner.op())) || (falling(op.op()) && falling(inner.op()));
            if !same_way || !simple(inner.left) || !simple(inner.right) || !simple(op.right) {
                continue;
            }
            if expr.ancestors().any(|a| a.kind() == tx0_cpp::kind::TEMPLATE_ARGS) {
                continue;
            }
            cx.report(
                expr,
                "the comparisons are chained, so the result of the first is compared as a number",
            )
            .note("join the comparisons with `&&`")
            .emit();
        }
    }
}
