use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{LIKE_EXPR, LIKE_KW};

use super::info;
use crate::syntax::string_value;

/// `name LIKE '%abc'`: a pattern that starts with a wildcard cannot use an index on the
/// column, so every row is read. A full-text or trigram index serves such searches.
pub(crate) struct LeadingWildcardLike(RuleInfo);

impl LeadingWildcardLike {
    pub(crate) fn new() -> Self {
        Self(info(
            "leading-wildcard-like",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a `LIKE` pattern starts with a wildcard, so no index on the column helps",
        ))
    }
}

impl Default for LeadingWildcardLike {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LeadingWildcardLike {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(LIKE_EXPR) {
            if node.child_token(LIKE_KW).is_none() {
                continue;
            }
            let Some(pattern) = node.children().nth(1) else { continue };
            if string_value(pattern)
                .is_some_and(|v| v.len() > 1 && (v.starts_with('%') || v.starts_with('_')))
            {
                super::report(cx, pattern, "a leading wildcard makes the database read every row").emit();
            }
        }
    }
}
