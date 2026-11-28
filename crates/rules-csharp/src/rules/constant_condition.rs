use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use crate::syntax::{bool_value, condition};

use super::info;

/// `if (false)` never runs its body and `if (true)` always does, so either the branch or the
/// test is dead. `while (true)` and `for (;;)` are the usual way to write an endless loop,
/// and are left alone, as are `do ... while (true)` and `do ... while (false)`.
pub(crate) struct ConstantCondition(RuleInfo);

impl ConstantCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-condition",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `if` or loop tests the literal `true` or `false`",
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
        if !crate::syntax::text_has(cx, &["(true)", "(false)"]) {
            return;
        }
        for kind in [IF_STMT, WHILE_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(cond) = condition(stmt) else { continue };
                let Some(value) = bool_value(cond) else { continue };
                if kind == WHILE_STMT && value {
                    continue;
                }
                let keyword = if kind == IF_STMT { "if" } else { "while" };
                cx.report(cond, format!("`{keyword}` tests the constant `{value}`")).emit();
            }
        }
    }
}
