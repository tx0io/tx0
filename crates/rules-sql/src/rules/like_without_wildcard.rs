use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{ESCAPE_KW, LIKE_EXPR, LIKE_KW};

use super::info;
use crate::syntax::string_value;

/// `name LIKE 'abc'` without `%` or `_` is an equality test written as a pattern. Either a
/// wildcard was forgotten, or `=` says it more plainly and lets the database use an index
/// in every case.
pub(crate) struct LikeWithoutWildcard(RuleInfo);

impl LikeWithoutWildcard {
    pub(crate) fn new() -> Self {
        Self(info(
            "like-without-wildcard",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a `LIKE` pattern has no wildcard, so it tests for equality",
        ))
    }
}

impl Default for LikeWithoutWildcard {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LikeWithoutWildcard {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(LIKE_EXPR) {
            if node.child_token(LIKE_KW).is_none() || node.child_token(ESCAPE_KW).is_some() {
                continue;
            }
            let Some(pattern) = node.children().nth(1) else { continue };
            let Some(value) = string_value(pattern) else { continue };
            if value.contains(['%', '_', '[', '\\']) || value.is_empty() {
                continue;
            }
            super::report(cx, pattern, "this pattern has no `%` or `_`; `LIKE` compares for equality here")
                .emit();
        }
    }
}
