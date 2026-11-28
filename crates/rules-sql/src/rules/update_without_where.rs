use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{UPDATE_STMT, WHERE_CLAUSE};

use super::info;
use crate::syntax::has_error;

/// `UPDATE t SET ...` without `WHERE` changes every row of the table. That is sometimes
/// meant, as in a migration that fills a new column, and often a condition that was lost.
/// Temporary tables and table variables are left alone.
pub(crate) struct UpdateWithoutWhere(RuleInfo);

impl UpdateWithoutWhere {
    pub(crate) fn new() -> Self {
        Self(info(
            "update-without-where",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an `UPDATE` has no `WHERE` clause and changes every row",
        ))
    }
}

impl Default for UpdateWithoutWhere {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UpdateWithoutWhere {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for update in cx.nodes_of(UPDATE_STMT) {
            if update.child(WHERE_CLAUSE).is_some()
                || has_error(update)
                || super::delete_without_where::temporary(update)
            {
                continue;
            }
            let Some(keyword) = update.first_token() else { continue };
            let report_on = keyword.parent();
            super::report(cx, report_on, "this `UPDATE` has no `WHERE` and changes every row").emit();
        }
    }
}
