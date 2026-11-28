use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `x++` gives the value before the increment. `x = x++` increments `x` and then assigns the
/// old value to it again, so `x` does not change.
pub(crate) struct IncrementAssignedBack(RuleInfo);

impl IncrementAssignedBack {
    pub(crate) fn new() -> Self {
        Self(info(
            "postfix-increment-assigned-back",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`x = x++` assigns the old value back, so the increment is lost",
        ))
    }
}

impl Default for IncrementAssignedBack {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IncrementAssignedBack {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(ASSIGNMENT) {
            if operator(node).is_none_or(|op| op.kind() != EQ) {
                continue;
            }
            let Some((target, value)) = operands(node) else { continue };
            let value = unparen(value);
            if value.kind() != POSTFIX_EXPR
                || value.last_token().is_none_or(|t| !matches!(t.kind(), PLUS2 | MINUS2))
            {
                continue;
            }
            if value.first_child().is_none_or(|v| !same_tokens(v, target)) {
                continue;
            }
            cx.report(node, format!("`{}` leaves the variable unchanged", one_line(node)))
                .note("write `x++` or `x += 1` alone")
                .emit();
        }
    }
}
