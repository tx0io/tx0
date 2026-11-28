use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use tx0_java::kind::CONDITIONAL_EXPR;

use crate::syntax::{negates, operation, unparen};

/// `!done ? wait() : finish()` makes the reader undo the negation to find which branch
/// runs when; `done ? finish() : wait()` says the same directly.
///
/// Reported is a conditional expression whose condition is a `!` or a `!=` comparison.
pub(crate) struct NegatedTernaryCondition(RuleInfo);

impl NegatedTernaryCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "negated-ternary-condition",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the condition of a conditional expression is negated, where swapping the branches reads plainer",
        ))
    }
}

impl Default for NegatedTernaryCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegatedTernaryCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for expr in cx.nodes_of(CONDITIONAL_EXPR) {
            let Some(condition) = expr.first_child().map(unparen) else { continue };
            let negated = negates(condition) || operation(condition).is_some_and(|o| o.operator == "!=");
            if negated {
                found.push((condition, "a negated condition; swapping the branches reads plainer"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
