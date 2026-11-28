use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, EXPR_LIST, EXPR_STMT, SHORT_VAR_DECL};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::sql::{is_sql, statements};

/// `db.Query("UPDATE jobs SET done = true")` as a statement, or `_, err := db.Query(...)`:
/// `Query` returns rows that hold a connection of the pool until they are closed, so
/// dropping them leaks the connection, and enough leaks block the program. A statement
/// whose rows are not wanted is run with `Exec`.
///
/// Reported is a call of `Query` or `QueryContext` with a constant SQL statement, in a file
/// that imports `database/sql`, whose rows are discarded: the call is an expression
/// statement, or its first result is assigned to `_`.
pub(crate) struct QueryRowsDropped(RuleInfo);

impl QueryRowsDropped {
    pub(crate) fn new() -> Self {
        Self(info(
            "query-rows-dropped",
            Tier::Default,
            Level::Warning,
            &["bug", "resources"],
            "the rows of a query are discarded without being closed, which leaks a connection",
        ))
    }
}

impl Default for QueryRowsDropped {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for QueryRowsDropped {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !cx.text().contains("Query") {
            return;
        }
        let scopes = Scopes::of(cx);
        for statement in statements(cx, &scopes) {
            if !matches!(statement.method, b"Query" | b"QueryContext") || !is_sql(&statement.text) {
                continue;
            }
            let call = statement.call;
            let Some(parent) = call.parent() else { continue };
            let dropped = if parent.kind() == EXPR_STMT {
                true
            } else if parent.kind() == EXPR_LIST {
                parent.parent().is_some_and(|stmt| {
                    (stmt.kind() == ASSIGN_STMT || stmt.kind() == SHORT_VAR_DECL)
                        && stmt.children().nth(1) == Some(parent)
                        && stmt
                            .first_child()
                            .and_then(tx0_syntax::SyntaxNode::first_child)
                            .is_some_and(|first| first.text() == b"_")
                })
            } else {
                false
            };
            if dropped {
                cx.report(
                    call,
                    "the rows are dropped without `Close`, so their connection is never returned",
                )
                .note("use `Exec` for statements whose rows are not read")
                .emit();
            }
        }
    }
}
