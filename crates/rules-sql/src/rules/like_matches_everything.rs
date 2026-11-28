use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{LIKE_EXPR, LIKE_KW, NOT_KW};

use super::info;
use crate::syntax::string_value;

/// `x LIKE '%'` matches every value except NULL, so it filters nothing but NULLs, which
/// `IS NOT NULL` says; `NOT LIKE '%'` matches nothing.
pub(crate) struct LikeMatchesEverything(RuleInfo);

impl LikeMatchesEverything {
    pub(crate) fn new() -> Self {
        Self(info(
            "like-matches-everything",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `LIKE` pattern of only `%` matches every value that is not NULL",
        ))
    }
}

impl Default for LikeMatchesEverything {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LikeMatchesEverything {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(LIKE_EXPR) {
            if node.child_token(LIKE_KW).is_none() {
                continue;
            }
            let Some(pattern) = node.children().nth(1) else { continue };
            if string_value(pattern).is_some_and(|v| !v.is_empty() && v.chars().all(|c| c == '%')) {
                let message = if node.child_token(NOT_KW).is_some() {
                    "`NOT LIKE '%'` matches nothing"
                } else {
                    "`LIKE '%'` matches every value except NULL; use `IS NOT NULL`"
                };
                super::report(cx, node, message).emit();
            }
        }
    }
}
