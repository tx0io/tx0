use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    BINARY_EXPR, IN_EXPR, QUERY_SPEC, ROW_EXPR, SELECT_ITEM, SELECT_LIST, SELECT_STMT, STAR_EXPR, SUBQUERY,
};
use tx0_syntax::SyntaxNode;

use super::info;

/// `x IN (SELECT a, b FROM t)` or `x = (SELECT a, b ...)`: a single value is compared with a
/// subquery that returns several columns, which the database rejects.
pub(crate) struct SubqueryColumnCount(RuleInfo);

impl SubqueryColumnCount {
    pub(crate) fn new() -> Self {
        Self(info(
            "subquery-column-count",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a single value is compared with a subquery that returns several columns",
        ))
    }
}

impl Default for SubqueryColumnCount {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SubqueryColumnCount {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for sub in cx.nodes_of(SUBQUERY) {
            let Some(parent) = sub.parent() else { continue };
            if parent.kind() != IN_EXPR && parent.kind() != BINARY_EXPR {
                continue;
            }
            let Some(left) = parent.first_child() else { continue };
            if left == sub || left.kind() == ROW_EXPR {
                continue;
            }
            if let Some(width) = width(sub)
                && width > 1
            {
                super::report(
                    cx,
                    sub,
                    format!("this subquery returns {width} columns where one value is compared"),
                )
                .emit();
            }
        }
    }
}

fn width(sub: SyntaxNode<'_>) -> Option<usize> {
    let spec = sub.child(SELECT_STMT)?.child(QUERY_SPEC)?;
    let items: Vec<_> = spec.child(SELECT_LIST)?.children().filter(|i| i.kind() == SELECT_ITEM).collect();
    if items.iter().any(|i| i.first_child().is_some_and(|e| e.kind() == STAR_EXPR)) {
        return None;
    }
    Some(items.len())
}
