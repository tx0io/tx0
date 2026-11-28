use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::TABLE_HINT;

use super::info;

/// Index hints such as `WITH (INDEX(ix))`, `FORCESEEK`, `USE INDEX` or `FORCE INDEX` fix
/// the plan by hand: when the data changes, the hint keeps forcing a plan that no longer
/// fits, and dropping the index breaks the query.
pub(crate) struct QueryHint(RuleInfo);

impl QueryHint {
    pub(crate) fn new() -> Self {
        Self(info(
            "index-hint",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a query forces the choice of an index",
        ))
    }
}

impl Default for QueryHint {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QueryHint {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for hint in cx.nodes_of(TABLE_HINT) {
            let forced = hint.tokens().any(|t| {
                let text = t.text();
                text.eq_ignore_ascii_case(b"index")
                    || text.eq_ignore_ascii_case(b"forceseek")
                    || text.eq_ignore_ascii_case(b"forcescan")
            });
            if forced {
                super::report(cx, hint, "a forced index keeps its plan when the data no longer fits it")
                    .emit();
            }
        }
    }
}
