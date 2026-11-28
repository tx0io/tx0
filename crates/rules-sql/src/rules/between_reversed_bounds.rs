use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::BETWEEN_EXPR;

use super::info;
use crate::syntax::integer;

/// `x BETWEEN 10 AND 1` is never true: `BETWEEN` tests `10 <= x AND x <= 1`. The bounds are
/// swapped. PostgreSQL's `BETWEEN SYMMETRIC`, which accepts either order, is left alone.
pub(crate) struct BetweenReversedBounds(RuleInfo);

impl BetweenReversedBounds {
    pub(crate) fn new() -> Self {
        Self(info(
            "between-reversed-bounds",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the lower bound of `BETWEEN` is greater than the upper bound, so the test is never true",
        ))
    }
}

impl Default for BetweenReversedBounds {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BetweenReversedBounds {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BETWEEN_EXPR) {
            if node.child_tokens().any(|t| t.text().eq_ignore_ascii_case(b"symmetric")) {
                continue;
            }
            let operands: Vec<_> = node.children().collect();
            let [_, low, high] = operands.as_slice() else { continue };
            let (Some(lo), Some(hi)) = (integer(*low), integer(*high)) else { continue };
            if lo > hi {
                super::report(
                    cx,
                    node,
                    format!("`BETWEEN {lo} AND {hi}` is never true; the bounds are swapped"),
                )
                .emit();
            }
        }
    }
}
