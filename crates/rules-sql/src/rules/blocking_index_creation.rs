use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CREATE_INDEX_STMT, CREATE_TABLE_STMT, OBJECT_NAME};

use super::info;
use crate::syntax::{dialect, parts};

/// PostgreSQL's `CREATE INDEX` without `CONCURRENTLY` blocks writes to the table until the
/// index is built, which on a large table is an outage. Indexes on tables created in the
/// same file are left alone, since nobody writes to those yet.
pub(crate) struct BlockingIndexCreation(RuleInfo);

impl BlockingIndexCreation {
    pub(crate) fn new() -> Self {
        Self(info(
            "blocking-index-creation",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a PostgreSQL index is created without `CONCURRENTLY`, which blocks writes to the table",
        ))
    }
}

impl Default for BlockingIndexCreation {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BlockingIndexCreation {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::Postgres {
            return;
        }
        let created: Vec<String> = cx
            .nodes_of(CREATE_TABLE_STMT)
            .filter_map(|c| c.child(OBJECT_NAME).and_then(|n| parts(n).pop()))
            .collect();
        for index in cx.nodes_of(CREATE_INDEX_STMT) {
            if index.tokens().any(|t| t.text().eq_ignore_ascii_case(b"concurrently")) {
                continue;
            }
            let table = index.child(OBJECT_NAME).and_then(|n| parts(n).pop());
            if table.is_some_and(|t| created.contains(&t)) {
                continue;
            }
            super::report(
                cx,
                index,
                "this blocks writes to the table while the index is built; use `CONCURRENTLY`",
            )
            .emit();
        }
    }
}
