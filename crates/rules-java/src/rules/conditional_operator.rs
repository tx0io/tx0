use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Some teams write every choice as an `if`, which can hold a comment and a breakpoint for
/// each branch. This rule reports each conditional expression for them.
pub(crate) struct ConditionalOperator(RuleInfo);

impl ConditionalOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "conditional-operator",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is chosen with the conditional operator `?:`",
        ))
    }
}

impl Default for ConditionalOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionalOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<_> = cx.nodes_of(tx0_java::kind::CONDITIONAL_EXPR).collect();
        found.sort_by_key(|n| n.id());
        for expr in found {
            cx.report(expr, "this value is chosen with `?:`").emit();
        }
    }
}
