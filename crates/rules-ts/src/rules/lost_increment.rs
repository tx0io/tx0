use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_ts::kind::{ASSIGN_EXPR, POSTFIX_EXPR};

use super::info;
use crate::syntax::{operation, recovered, same_tokens, unparen};

/// `count = count++`: the postfix increment gives the old value, which the assignment
/// then writes back, so `count` does not change. `count++` alone or `count += 1` was
/// meant.
///
/// Reported are assignments of `x++` or `x--` to the same `x`, written with the same
/// tokens.
pub(crate) struct LostIncrement(RuleInfo);

impl LostIncrement {
    pub(crate) fn new() -> Self {
        Self(info(
            "lost-increment",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a variable is assigned its own postfix increment, so it keeps its old value",
        ))
    }
}

impl Default for LostIncrement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LostIncrement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for assign in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(assign).filter(|o| o.operator == "=") else { continue };
            let right = unparen(op.right);
            if right.kind() != POSTFIX_EXPR {
                continue;
            }
            let Some(target) = right.first_child() else { continue };
            if !same_tokens(op.left, target) || recovered(assign) {
                continue;
            }
            cx.report(assign, "the assignment writes back the value from before the increment").emit();
        }
    }
}
