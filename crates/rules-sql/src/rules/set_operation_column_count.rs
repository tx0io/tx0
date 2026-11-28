use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    COMPOUND_QUERY, QUERY_SPEC, ROW_EXPR, SELECT_ITEM, SELECT_LIST, STAR_EXPR, VALUES_CLAUSE,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{has_error, query_specs};

/// `SELECT a, b FROM x UNION SELECT a FROM y`: the queries of a set operation return
/// different numbers of columns, which the database rejects. Queries with `*` are left
/// alone, since their width depends on the tables.
pub(crate) struct SetOperationColumnCount(RuleInfo);

impl SetOperationColumnCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "set-operation-column-count",
            Tier::Default,
            Level::Error,
            &["bug"],
            "the queries of `UNION`, `INTERSECT` or `EXCEPT` return different numbers of columns",
        ))
    }
}

impl Default for SetOperationColumnCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SetOperationColumnCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for compound in cx.nodes_of(COMPOUND_QUERY) {
            if compound.parent().is_some_and(|p| p.kind() == COMPOUND_QUERY) || has_error(compound) {
                continue;
            }
            let mut branches: Vec<SyntaxNode<'_>> = query_specs(compound);
            branches.extend(compound.children().filter(|c| c.kind() == VALUES_CLAUSE));
            let widths: Vec<(SyntaxNode<'_>, Option<usize>)> =
                branches.into_iter().map(|b| (b, width(b))).collect();
            let Some(&(_, Some(expected))) = widths.first() else { continue };
            for (branch, found) in widths.iter().skip(1) {
                if let Some(found) = found
                    && *found != expected
                {
                    super::report(
                        cx,
                        *branch,
                        format!("this query returns {found} columns, the first returns {expected}"),
                    )
                    .emit();
                }
            }
        }
    }
}

/// The number of columns a branch returns, if it is known without the tables.
fn width(branch: SyntaxNode<'_>) -> Option<usize> {
    if branch.kind() == VALUES_CLAUSE {
        return branch.children().find(|r| r.kind() == ROW_EXPR).map(|r| r.children().count());
    }
    if branch.kind() != QUERY_SPEC {
        return None;
    }
    let list = branch.child(SELECT_LIST)?;
    let items: Vec<SyntaxNode<'_>> = list.children().filter(|i| i.kind() == SELECT_ITEM).collect();
    if items.is_empty() || items.iter().any(|i| i.first_child().is_some_and(|e| e.kind() == STAR_EXPR)) {
        return None;
    }
    Some(items.len())
}
