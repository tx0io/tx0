use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{EXPR_LIST, IN_EXPR, NOT_KW};

use super::info;
use crate::syntax::is_null;

/// `x IN (1, NULL)` never matches through the NULL: `x = NULL` is unknown, not true, so a
/// row where `x` is NULL is not found. Code that lists NULL usually meant `OR x IS NULL`.
pub(crate) struct InNullLiteral(RuleInfo);

impl InNullLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "in-null-literal",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an `IN` list holds NULL, which matches nothing",
        ))
    }
}

impl Default for InNullLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InNullLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IN_EXPR) {
            if node.child_token(NOT_KW).is_some() {
                continue;
            }
            let Some(list) = node.child(EXPR_LIST) else { continue };
            if let Some(null) = list.children().find(|e| is_null(*e)) {
                super::report(cx, null, "NULL in an `IN` list matches no row; test `IS NULL` separately")
                    .emit();
            }
        }
    }
}
