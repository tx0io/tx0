use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{
    ARG_LIST, ARRAY_EXPR, CREATE_VIEW_STMT, CTE, LIMIT_CLAUSE, LOCKING_CLAUSE, ORDER_BY_CLAUSE, QUERY_SPEC,
    SELECT_STMT, SUBQUERY, TOP_CLAUSE,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::dialect;

/// `SELECT * FROM (SELECT ... ORDER BY x) t`: a subquery's `ORDER BY` without a row limit
/// orders nothing the outer query keeps. Tables have no order, the outer query may return
/// the rows in any order, and SQL Server rejects it. The order belongs to the outer query.
///
/// Subqueries with `TOP`, `LIMIT`, `FETCH` or `FOR XML`, which use the order to choose or
/// shape rows, are left alone, and so are array constructors, which keep it, and Oracle,
/// whose `ROWNUM` filters rely on it.
pub(crate) struct OrderByInSubquery(RuleInfo);

impl OrderByInSubquery {
    pub(crate) fn new() -> Self {
        Self(info(
            "order-by-in-subquery",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a subquery, view or common table expression is ordered without a row limit, so the order is lost",
        ))
    }
}

impl Default for OrderByInSubquery {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OrderByInSubquery {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) == Dialect::PlSql {
            return;
        }
        for statement in cx.nodes_of(SELECT_STMT) {
            let Some(order) = statement.child(ORDER_BY_CLAUSE) else { continue };
            if !nested(statement) || limited(statement) {
                continue;
            }
            super::report(
                cx,
                order,
                "this `ORDER BY` has no effect outside the subquery; order the outer query",
            )
            .emit();
        }
    }
}

/// Whether a query is a subquery, a common table expression or a view's query, whose order
/// no one keeps.
fn nested(statement: SyntaxNode<'_>) -> bool {
    let Some(parent) = statement.parent() else { return false };
    match parent.kind() {
        k if k == SUBQUERY => parent.parent().is_some_and(|holder| {
            holder.kind() != ARRAY_EXPR && holder.kind() != ARG_LIST && holder.kind() != CTE
        }),
        k if k == CREATE_VIEW_STMT => true,
        _ => false,
    }
}

/// Whether a query limits or shapes its rows, which makes its order matter.
fn limited(statement: SyntaxNode<'_>) -> bool {
    statement.child(LIMIT_CLAUSE).is_some()
        || statement.child(LOCKING_CLAUSE).is_some()
        || statement
            .children()
            .filter(|c| c.kind() == QUERY_SPEC)
            .any(|spec| spec.child(TOP_CLAUSE).is_some())
}
