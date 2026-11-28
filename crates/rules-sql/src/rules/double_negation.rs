use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{NOT_KW, PREFIX_EXPR};

use super::info;
use crate::syntax::unparen;

/// `NOT NOT x` or `NOT (NOT x)` is `x`, apart from making the reader count.
pub(crate) struct DoubleNegation(RuleInfo);

impl DoubleNegation {
    pub(crate) fn new() -> Self {
        Self(info(
            "double-negation",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a condition is negated twice",
        ))
    }
}

impl Default for DoubleNegation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DoubleNegation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(PREFIX_EXPR) {
            if node.child_token(NOT_KW).is_none() {
                continue;
            }
            let Some(inner) = node.first_child().map(unparen) else { continue };
            if inner.kind() == PREFIX_EXPR && inner.child_token(NOT_KW).is_some() {
                super::report(cx, node, "a double negation; drop both `NOT`s").emit();
            }
        }
    }
}
