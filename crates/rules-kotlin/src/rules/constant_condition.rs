use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `if (false) { ... }` never runs its branch and `if (true)` always does; `while (false)`
/// never loops. Such code is usually a leftover from debugging. `while (true)` is a normal loop
/// and is not reported.
pub(crate) struct ConstantCondition(RuleInfo);

impl ConstantCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "literal-boolean-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `if` or `while` tests the literal `true` or `false`",
        ))
    }
}

impl Default for ConstantCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            let Some(condition) = if_condition(node) else { continue };
            if is_literal(condition, &[TRUE_KW, FALSE_KW]) {
                cx.report(condition, format!("the condition is always `{}`", text(unparen(condition))))
                    .emit();
            }
        }
        for node in cx.nodes_of(WHILE_STMT) {
            let Some(condition) = node.first_child() else { continue };
            if is_literal(condition, &[FALSE_KW]) {
                cx.report(condition, "the loop condition is always `false`, so the body never runs").emit();
            }
        }
    }
}
