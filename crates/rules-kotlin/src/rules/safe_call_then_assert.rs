use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `user?.name!!` stops at the null `user` and then throws on the null that the safe call
/// produced, so the `?.` hides where the null came from without preventing the exception.
/// Either the receiver can be null and the null case needs handling, or it cannot and `.` says
/// so.
pub(crate) struct SafeCallThenAssert(RuleInfo);

impl SafeCallThenAssert {
    pub(crate) fn new() -> Self {
        Self(info(
            "safe-call-then-not-null",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a safe call is followed by `!!`, which throws when the safe call gave `null`",
        ))
    }
}

impl Default for SafeCallThenAssert {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SafeCallThenAssert {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(POSTFIX_EXPR) {
            if node.last_token().is_none_or(|t| t.kind() != BANG2) {
                continue;
            }
            let Some(operand) = node.first_child() else { continue };
            let operand = unparen(operand);
            let safe = match operand.kind() {
                SAFE_EXPR => true,
                CALL_EXPR => operand.first_child().is_some_and(|c| c.kind() == SAFE_EXPR),
                _ => false,
            };
            if !safe {
                continue;
            }
            cx.report(node, format!("`{}` throws when the safe call gives null", one_line(node)))
                .note("handle the null case, or use `.` if the receiver cannot be null")
                .emit();
        }
    }
}
