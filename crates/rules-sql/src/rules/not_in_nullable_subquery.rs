use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    FROM_CLAUSE, IN_EXPR, IS_EXPR, NAME_REF, NOT_KW, NULL_KW, QUERY_SPEC, SELECT_ITEM, SELECT_LIST,
    SELECT_STMT, SUBQUERY, WHERE_CLAUSE,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Catalog, tables};
use crate::syntax::{last_part, same_code};

/// `x NOT IN (SELECT col FROM t)` returns no rows as soon as one `col` is NULL, since
/// whether `x` differs from NULL is unknown. When the file creates `t` and `col` may be
/// NULL, and the subquery does not exclude NULLs, `NOT EXISTS` or a `WHERE col IS NOT
/// NULL` in the subquery says what was meant.
pub(crate) struct NotInNullableSubquery(RuleInfo);

impl NotInNullableSubquery {
    pub(crate) fn new() -> Self {
        Self(info(
            "not-in-nullable-subquery",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`NOT IN` tests a subquery whose column may be NULL, which makes the test never true",
        ))
    }
}

impl Default for NotInNullableSubquery {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NotInNullableSubquery {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let catalog = cx.shared(Catalog::new);
        for node in cx.nodes_of(IN_EXPR) {
            if node.child_token(NOT_KW).is_none() {
                continue;
            }
            let Some(spec) =
                node.child(SUBQUERY).and_then(|s| s.child(SELECT_STMT)).and_then(|s| s.child(QUERY_SPEC))
            else {
                continue;
            };
            let Some(column) = single_column(spec) else { continue };
            let Some(column_name) = last_part(column) else { continue };
            let Some(from) = spec.child(FROM_CLAUSE) else { continue };
            let from_tables = tables(from);
            let [table] = from_tables.as_slice() else { continue };
            let Some(definition) = table.name.as_deref().and_then(|n| catalog.table(n)) else { continue };
            let Some(declared) = definition.column(&column_name) else { continue };
            if declared.not_null || excludes_null(spec, column) {
                continue;
            }
            super::report(
                cx,
                node,
                format!("`{column_name}` may be NULL, and then this `NOT IN` is never true"),
            )
            .label(column, "a nullable column")
            .note("use `NOT EXISTS`, or exclude NULL in the subquery")
            .emit();
        }
    }
}

/// The column a query selects, if it selects exactly one plain column.
fn single_column(spec: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let list = spec.child(SELECT_LIST)?;
    let mut items = list.children().filter(|i| i.kind() == SELECT_ITEM);
    let item = items.next()?;
    if items.next().is_some() {
        return None;
    }
    item.first_child().filter(|e| e.kind() == NAME_REF)
}

/// Whether the query's `WHERE` tests the column for `IS NOT NULL`.
fn excludes_null(spec: SyntaxNode<'_>, column: SyntaxNode<'_>) -> bool {
    let Some(clause) = spec.child(WHERE_CLAUSE) else { return false };
    clause.descendants().filter(|n| n.kind() == IS_EXPR).any(|test| {
        test.child_token(NOT_KW).is_some()
            && test.child_token(NULL_KW).is_some()
            && test
                .first_child()
                .is_some_and(|operand| same_code(operand, column) || last_part(operand) == last_part(column))
    })
}
