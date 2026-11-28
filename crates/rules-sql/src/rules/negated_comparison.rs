use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EQ, GT, GT_EQ, LT, LT_EQ, NEQ, NOT_KW, PREFIX_EXPR};

use super::info;
use crate::syntax::{binary, unparen};

/// `NOT (a = b)` is `a <> b`, and `NOT (a < b)` is `a >= b`; the inverted operator reads
/// directly.
pub(crate) struct NegatedComparison(RuleInfo);

impl NegatedComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a comparison is negated instead of inverted",
        ))
    }
}

impl Default for NegatedComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(PREFIX_EXPR) {
            if node.child_token(NOT_KW).is_none() {
                continue;
            }
            let Some(inner) = node.first_child().map(unparen) else { continue };
            if binary(inner).is_some_and(|b| [EQ, NEQ, LT, GT, LT_EQ, GT_EQ].contains(&b.op.kind())) {
                super::report(cx, node, "a negated comparison; invert the operator instead").emit();
            }
        }
    }
}
