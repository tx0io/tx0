use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    DELETE_STMT, FETCH_STMT, FOR_STMT, INSERT_STMT, SELECT_STMT, STMT_LIST, UPDATE_STMT, WHILE_STMT,
};
use tx0_syntax::SyntaxNode;

use super::info;

/// A loop over a cursor that changes rows one at a time, as in `WHILE @@FETCH_STATUS = 0
/// ... UPDATE ... FETCH NEXT` or `FOR r IN (SELECT ...) LOOP UPDATE ...`, sends one statement
/// per row; a single set-based `UPDATE ... FROM` or `MERGE` does the same work at once.
pub(crate) struct CursorLoop(RuleInfo);

impl CursorLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "cursor-loop",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "rows are changed one at a time in a loop over a cursor or query",
        ))
    }
}

impl Default for CursorLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CursorLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let loops: Vec<SyntaxNode<'_>> = cx.nodes_of(WHILE_STMT).chain(cx.nodes_of(FOR_STMT)).collect();
        for node in loops {
            let Some(body) = node.child(STMT_LIST) else { continue };
            let over_rows = if node.kind() == WHILE_STMT {
                body.descendants().any(|d| d.kind() == FETCH_STMT)
            } else {
                node.children().any(|c| {
                    c.kind() == SELECT_STMT
                        || c.descendants().any(|d| d.kind() == SELECT_STMT) && c.kind() != STMT_LIST
                })
            };
            let changes = body
                .descendants()
                .any(|d| matches!(d.kind(), k if k == UPDATE_STMT || k == DELETE_STMT || k == INSERT_STMT));
            if over_rows && changes {
                super::report(
                    cx,
                    node,
                    "this changes rows one at a time; a set-based statement does it at once",
                )
                .emit();
            }
        }
    }
}
