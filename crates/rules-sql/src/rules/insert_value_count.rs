use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_LIST, INSERT_STMT, ROW_EXPR, VALUES_CLAUSE};

use super::info;
use crate::syntax::has_error;

/// `INSERT INTO t (a, b) VALUES (1, 2, 3)`: a row has more or fewer values than the
/// column list names columns, which the database rejects.
pub(crate) struct InsertValueCount(RuleInfo);

impl InsertValueCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "insert-value-count",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a row of an `INSERT` has a different number of values than the column list has columns",
        ))
    }
}

impl Default for InsertValueCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsertValueCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for insert in cx.nodes_of(INSERT_STMT) {
            let (Some(columns), Some(values)) = (insert.child(COLUMN_LIST), insert.child(VALUES_CLAUSE))
            else {
                continue;
            };
            if has_error(insert) {
                continue;
            }
            let expected = columns.children().count();
            for row in values.children().filter(|r| r.kind() == ROW_EXPR) {
                let found = row.children().count();
                if found != expected {
                    super::report(cx, row, format!("this row has {found} values for {expected} columns"))
                        .emit();
                }
            }
        }
    }
}
