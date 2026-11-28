use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    FROM_CLAUSE, IN_EXPR, NAME_REF, QUERY_SPEC, SELECT_ITEM, SELECT_LIST, SELECT_STMT, SUBQUERY,
};

use super::info;
use crate::scope::tables;
use crate::syntax::parts;

/// `WHERE o.id IN (SELECT o.id FROM payments p)`: the subquery selects a column of the
/// outer query, not of its own table, so the test is true whenever the subquery has a row.
/// The column was meant to come from the subquery's table.
pub(crate) struct InSubqueryOuterColumn(RuleInfo);

impl InSubqueryOuterColumn {
    pub(crate) fn new() -> Self {
        Self(info(
            "in-subquery-outer-column",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the subquery of `IN` selects a column of the outer query instead of its own table",
        ))
    }
}

impl Default for InSubqueryOuterColumn {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for InSubqueryOuterColumn {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for test in cx.nodes_of(IN_EXPR) {
            let Some(inner) =
                test.child(SUBQUERY).and_then(|s| s.child(SELECT_STMT)).and_then(|s| s.child(QUERY_SPEC))
            else {
                continue;
            };
            let Some(item) =
                inner.child(SELECT_LIST).and_then(|l| l.children().find(|i| i.kind() == SELECT_ITEM))
            else {
                continue;
            };
            let Some(column) = item.first_child().filter(|c| c.kind() == NAME_REF) else { continue };
            let names = parts(column);
            let [qualifier, _] = names.as_slice() else { continue };
            let Some(inner_from) = inner.child(FROM_CLAUSE) else { continue };
            if tables(inner_from).iter().any(|t| t.reference() == Some(qualifier.as_str())) {
                continue;
            }
            let outer = test.ancestors().find(|a| a.kind() == QUERY_SPEC).and_then(|q| q.child(FROM_CLAUSE));
            if outer
                .is_some_and(|from| tables(from).iter().any(|t| t.reference() == Some(qualifier.as_str())))
            {
                super::report(cx, column, format!("`{qualifier}` is a table of the outer query, so the subquery returns the outer row's value"))
                    .emit();
            }
        }
    }
}
