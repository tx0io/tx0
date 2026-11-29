use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `a == b` on a line of its own computes a `Boolean` and drops it. It is usually an
/// assignment written with `==`, or an assertion that lost its `check` or `assert`.
pub(crate) struct DiscardedComparison(RuleInfo);

impl DiscardedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-result-unused",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a comparison or type check is a statement of its own, and its result is dropped",
        ))
    }
}

impl Default for DiscardedComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DiscardedComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [BINARY_EXPR, IS_EXPR] {
            for node in cx.nodes_of(kind) {
                if kind == BINARY_EXPR {
                    let Some(op) = operator(node) else { continue };
                    if !matches!(op.kind(), EQ2 | NEQ | EQ3 | NEQ2 | LT | GT | LT_EQ | GT_EQ) {
                        continue;
                    }
                }
                if !is_discarded(node) {
                    continue;
                }
                cx.report(node, format!("the result of `{}` is not used", snippet(node)))
                    .note("assign it, test it, or remove it")
                    .emit();
            }
        }
    }
}
