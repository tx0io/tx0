use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_LIST, INSERT_STMT, ROW_EXPR, VALUES_CLAUSE};

use super::info;
use crate::syntax::has_error;

/// `VALUES (1, 2), (3)`: the rows of a `VALUES` list differ in length, which the database
/// rejects. Inserts with a column list are left to the rule that compares with the list.
pub(crate) struct ValuesRowLength(RuleInfo);

impl ValuesRowLength {
    pub(crate) fn new() -> Self {
        Self(info(
            "values-row-length",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the rows of a `VALUES` list have different numbers of values",
        ))
    }
}

impl Default for ValuesRowLength {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ValuesRowLength {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for values in cx.nodes_of(VALUES_CLAUSE) {
            let insert = values.parent().filter(|p| p.kind() == INSERT_STMT);
            if insert.is_some_and(|i| i.child(COLUMN_LIST).is_some()) || has_error(values) {
                continue;
            }
            let mut rows = values.children().filter(|r| r.kind() == ROW_EXPR);
            let Some(first) = rows.next() else { continue };
            let expected = first.children().count();
            for row in rows {
                let found = row.children().count();
                if found != expected {
                    super::report(cx, row, format!("this row has {found} values, the first has {expected}"))
                        .emit();
                }
            }
        }
    }
}
