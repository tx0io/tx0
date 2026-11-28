use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXPR_LIST, IN_EXPR, NOT_KW};

use super::info;
use crate::syntax::is_null;

/// `x NOT IN (1, NULL)` is never true. `NOT IN` means "different from every element", and
/// whether `x` differs from NULL is unknown, so the whole test is unknown or false, and a
/// query filtered by it returns no rows.
pub(crate) struct NotInNullLiteral(RuleInfo);

impl NotInNullLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-in-null-literal",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a `NOT IN` list holds NULL, so the test is never true",
        ))
    }
}

impl Default for NotInNullLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotInNullLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IN_EXPR) {
            if node.child_token(NOT_KW).is_none() {
                continue;
            }
            let Some(list) = node.child(EXPR_LIST) else { continue };
            if let Some(null) = list.children().find(|e| is_null(*e)) {
                super::report(cx, node, "`NOT IN` with NULL in the list is never true")
                    .label(null, "this NULL makes every comparison unknown")
                    .emit();
            }
        }
    }
}
