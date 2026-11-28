use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::COLUMN_DEF;

use super::info;
use crate::syntax::dialect;

/// SQLite's `AUTOINCREMENT` keeps a table of the largest key ever used, which costs on
/// every insert; an `INTEGER PRIMARY KEY` already gets new keys automatically. The SQLite
/// documentation advises against it unless keys must never be reused.
pub(crate) struct SqliteAutoincrement(RuleInfo);

impl SqliteAutoincrement {
    pub(crate) fn new() -> Self {
        Self(info(
            "sqlite-autoincrement",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a SQLite key uses `AUTOINCREMENT`, which costs on every insert",
        ))
    }
}

impl Default for SqliteAutoincrement {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SqliteAutoincrement {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) != Dialect::Sqlite {
            return;
        }
        for column in cx.nodes_of(COLUMN_DEF) {
            if let Some(token) =
                column.child_tokens().find(|t| t.text().eq_ignore_ascii_case(b"autoincrement"))
            {
                super::report_token(
                    cx,
                    token,
                    "`AUTOINCREMENT` is rarely needed; `INTEGER PRIMARY KEY` already assigns keys",
                )
                .emit();
            }
        }
    }
}
