use tx0_c::kind::{IF_STMT, INT_LITERAL};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{literal_token, unparen};

/// `if (0) { ... }` or `if (1)`: one branch is dead code kept in a form the compiler still
/// checks; a comment or removing the code says the same more plainly.
pub(crate) struct ConstantIfCondition(RuleInfo);

impl ConstantIfCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-if-condition",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "the condition of an `if` is a constant, so one branch never runs",
        ))
    }
}

impl Default for ConstantIfCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantIfCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(condition) = stmt.first_child().map(unparen) else { continue };
            if literal_token(condition).is_none_or(|t| t.kind() != INT_LITERAL) || !as_written(&scopes, stmt)
            {
                continue;
            }
            cx.report(condition, "the condition is a constant").emit();
        }
    }
}
