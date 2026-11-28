use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COMMA, FROM_CLAUSE};

use super::info;

/// `FROM a, b WHERE a.id = b.a_id` joins in `WHERE`, where a missing condition silently
/// becomes a cross join and the join is mixed with the filters. `JOIN ... ON` keeps each
/// condition with its table.
pub(crate) struct CommaJoin(RuleInfo);

impl CommaJoin {
    pub(crate) fn new() -> Self {
        Self(info(
            "comma-join",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "tables are joined by commas in `FROM`",
        ))
    }
}

impl Default for CommaJoin {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CommaJoin {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for from in cx.nodes_of(FROM_CLAUSE) {
            if from.child_token(COMMA).is_some() {
                super::report(cx, from, "tables joined by commas; use `JOIN ... ON`").emit();
            }
        }
    }
}
