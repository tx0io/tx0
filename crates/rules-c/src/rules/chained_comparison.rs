use tx0_c::kind::BINARY_EXPR;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::parts::relational;
use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::operation;

/// `if (0 <= x < 10)`: comparisons do not chain in C. The first gives 0 or 1, which is
/// then compared with the bound, so the condition does not test a range;
/// `0 <= x && x < 10` was meant.
///
/// The operand of a `<`, `<=`, `>` or `>=` must be another such comparison without
/// parentheses around it. `a < b > c` is left alone, which is how a C++ template argument
/// in a header reads to a C parser.
pub(crate) struct ChainedComparison(RuleInfo);

impl ChainedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "chained-comparison",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a comparison is compared again as in mathematics, but C compares its 0 or 1 result",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| relational(o.op())) else { continue };
            let inner =
                op.left.kind() == BINARY_EXPR && operation(op.left).is_some_and(|o| relational(o.op()));
            // `cast <T *> (x)` in a C++ header read as C.
            let template =
                op.op() == tx0_c::kind::GT && operation(op.left).is_some_and(|o| o.op() == tx0_c::kind::LT);
            // A chain `a < b < c < d` is reported once, at its first two comparisons: a finding
            // for every link of a long chain would cost time in the square of its length.
            let longer = operation(op.left).is_some_and(|o| {
                o.left.kind() == BINARY_EXPR && operation(o.left).is_some_and(|l| relational(l.op()))
            });
            if !inner || longer || template || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, "the first comparison gives 0 or 1, and that is what is compared next")
                .note("join two comparisons with `&&` to test a range")
                .emit();
        }
    }
}
