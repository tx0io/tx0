use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{DELETE_STMT, OBJECT_NAME, TABLE_REF, USING_CLAUSE, VARIABLE, WHERE_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::has_error;

/// `DELETE FROM t` without `WHERE` removes every row. `TRUNCATE` says that on purpose; a
/// `DELETE` without a condition is often one that was lost. Temporary tables and table
/// variables are left alone.
pub(crate) struct DeleteWithoutWhere(RuleInfo);

impl DeleteWithoutWhere {
    pub(crate) fn new() -> Self {
        Self(info(
            "delete-without-where",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a `DELETE` has no `WHERE` clause and removes every row",
        ))
    }
}

impl Default for DeleteWithoutWhere {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DeleteWithoutWhere {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for delete in cx.nodes_of(DELETE_STMT) {
            if delete.child(WHERE_CLAUSE).is_some()
                || delete.child(USING_CLAUSE).is_some()
                || has_error(delete)
                || temporary(delete)
            {
                continue;
            }
            super::report(cx, delete, "this `DELETE` has no `WHERE` and removes every row").emit();
        }
    }
}

/// Whether the target of a statement is a temporary table or a table variable: `#t`, `@t`.
pub(crate) fn temporary(statement: SyntaxNode<'_>) -> bool {
    let Some(table) = statement.descendants().find(|n| n.kind() == TABLE_REF) else { return false };
    let Some(name) = table.child(OBJECT_NAME).and_then(tx0_syntax::SyntaxNode::first_token) else {
        return false;
    };
    name.kind() == VARIABLE || name.text().starts_with(b"#")
}
