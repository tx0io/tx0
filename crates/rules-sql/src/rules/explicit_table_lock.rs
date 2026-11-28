use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{GENERIC_STMT, TABLE_HINT};

use super::info;

/// `LOCK TABLE t` or a `TABLOCKX` hint locks the whole table, so every other session that
/// touches it waits. Row-level locking, which the databases do on their own, is rarely
/// worth giving up.
pub(crate) struct ExplicitTableLock(RuleInfo);

impl ExplicitTableLock {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-table-lock",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "a whole table is locked explicitly",
        ))
    }
}

impl Default for ExplicitTableLock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitTableLock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for statement in cx.nodes_of(GENERIC_STMT) {
            let mut tokens = statement.child_tokens();
            if tokens.next().is_some_and(|t| t.text().eq_ignore_ascii_case(b"lock"))
                && tokens.next().is_some_and(|t| {
                    t.text().eq_ignore_ascii_case(b"table") || t.text().eq_ignore_ascii_case(b"tables")
                })
            {
                super::report(cx, statement, "this locks the whole table for every other session").emit();
            }
        }
        for hint in cx.nodes_of(TABLE_HINT) {
            if hint.tokens().any(|t| t.text().eq_ignore_ascii_case(b"tablockx")) {
                super::report(cx, hint, "this locks the whole table for every other session").emit();
            }
        }
    }
}
