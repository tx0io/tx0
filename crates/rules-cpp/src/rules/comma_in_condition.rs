use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BINARY_EXPR, COMMA, IF_STMT, WHILE_STMT};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `if (a, b)`: the comma operator evaluates `a`, throws its value away and tests only
/// `b`; usually `&&` or `||` was meant, or a statement was squeezed into the condition.
pub(crate) struct CommaInCondition(RuleInfo);

impl CommaInCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "comma-in-condition",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "the condition of an `if` or loop is a comma expression, so only its last part decides",
        ))
    }
}

impl Default for CommaInCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommaInCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for kind in [IF_STMT, WHILE_STMT] {
            for stmt in cx.nodes_of(kind) {
                let Some(condition) = stmt.first_child() else { continue };
                if condition.kind() != BINARY_EXPR
                    || operation(unparen(condition)).is_none_or(|o| o.op() != COMMA)
                {
                    continue;
                }
                if !as_written(&scopes, stmt) {
                    continue;
                }
                cx.report(condition, "only the last part of this comma expression decides the condition")
                    .note("use `&&` or `||` to combine conditions")
                    .emit();
            }
        }
    }
}
