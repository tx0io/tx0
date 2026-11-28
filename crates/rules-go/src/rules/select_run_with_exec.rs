use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::sql::{keyword, statements};

/// `db.Exec("SELECT count(*) FROM users")`: `Exec` runs the statement and throws away the
/// rows it returns, so the result the query was written for never reaches the program.
/// `QueryRow` or `Query` reads it.
///
/// Reported is a call of `Exec` or `ExecContext`, in a file that imports `database/sql`,
/// whose constant statement starts with `SELECT`.
pub(crate) struct SelectRunWithExec(RuleInfo);

impl SelectRunWithExec {
    pub(crate) fn new() -> Self {
        Self(info(
            "select-run-with-exec",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `SELECT` is run with `Exec`, which discards the rows it returns",
        ))
    }
}

impl Default for SelectRunWithExec {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SelectRunWithExec {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Exec") {
            return;
        }
        let scopes = Scopes::of(cx);
        for statement in statements(cx, &scopes) {
            if matches!(statement.method, b"Exec" | b"ExecContext") && keyword(&statement.text) == b"SELECT" {
                cx.report(statement.call, "`Exec` discards the rows of this `SELECT`")
                    .note("read them with `QueryRow` or `Query`")
                    .emit();
            }
        }
    }
}
