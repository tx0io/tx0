use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{COLUMN_LIST, INSERT_STMT, OBJECT_NAME, VARIABLE};

use super::info;

/// `INSERT INTO t VALUES (...)` without a column list depends on the order of the table's
/// columns: adding or reordering a column breaks the statement or, worse, puts values
/// into the wrong columns. Table variables and temporary tables are left alone.
pub(crate) struct InsertWithoutColumns(RuleInfo);

impl InsertWithoutColumns {
    pub(crate) fn new() -> Self {
        Self(info(
            "insert-without-columns",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "an `INSERT` has no column list and relies on the order of the table's columns",
        ))
    }
}

impl Default for InsertWithoutColumns {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InsertWithoutColumns {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for insert in cx.nodes_of(INSERT_STMT) {
            if insert.child(COLUMN_LIST).is_some()
                || insert.child_tokens().any(|t| t.kind() == tx0_sql::kind::SET_KW)
            {
                continue;
            }
            let Some(target) = insert.child(OBJECT_NAME) else { continue };
            if target.first_token().is_some_and(|t| t.kind() == VARIABLE || t.text().starts_with(b"#")) {
                continue;
            }
            super::report(
                cx,
                target,
                "without a column list the values depend on the order of the table's columns",
            )
            .emit();
        }
    }
}
