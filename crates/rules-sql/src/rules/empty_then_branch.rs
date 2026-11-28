use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ELSE_CLAUSE, IF_STMT, NULL_STMT, STMT_LIST};

use super::info;
use crate::syntax::statements;

/// `IF c THEN NULL; ELSE ... END IF`: the condition only matters negated, which `IF NOT c`
/// says directly.
pub(crate) struct EmptyThenBranch(RuleInfo);

impl EmptyThenBranch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-then-branch",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "the `THEN` branch of an `IF` does nothing and only its `ELSE` branch acts",
        ))
    }
}

impl Default for EmptyThenBranch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyThenBranch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_STMT) {
            let (Some(then), Some(_)) = (node.child(STMT_LIST), node.child(ELSE_CLAUSE)) else { continue };
            let mut body = statements(then).peekable();
            if body.peek().is_some() && body.all(|s| s.kind() == NULL_STMT) {
                super::report(cx, node, "the `THEN` branch does nothing; negate the condition instead")
                    .emit();
            }
        }
    }
}
