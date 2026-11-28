use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{
    BINARY_EXPR, GROUP_BY_CLAUSE, GT, GT_EQ, NEQ, QUERY_SPEC, SELECT_ITEM, SELECT_LIST, SELECT_STMT, SUBQUERY,
};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{binary, call_name, integer, unparen};

/// `(SELECT COUNT(*) FROM t WHERE ...) > 0` counts every matching row to learn whether
/// one exists. `EXISTS (SELECT 1 FROM t WHERE ...)` stops at the first.
pub(crate) struct CountForExistence(RuleInfo);

impl CountForExistence {
    pub(crate) fn new() -> Self {
        Self(info(
            "count-for-existence",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "rows are counted only to test whether any exist",
        ))
    }
}

impl Default for CountForExistence {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CountForExistence {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            let Some(b) = binary(node) else { continue };
            let op = b.op.kind();
            let (count, bound) = (unparen(b.left), b.right);
            let zero_test = (op == GT || op == NEQ) && integer(bound) == Some(0)
                || op == GT_EQ && integer(bound) == Some(1);
            if zero_test && counts_rows(count) {
                super::report(cx, node, "counting every row to test for one; use `EXISTS`").emit();
            }
        }
    }
}

/// Whether an expression is a subquery that selects only `COUNT(...)` without grouping.
fn counts_rows(node: SyntaxNode<'_>) -> bool {
    if node.kind() != SUBQUERY {
        return false;
    }
    let Some(spec) = node.child(SELECT_STMT).and_then(|s| s.child(QUERY_SPEC)) else { return false };
    if spec.child(GROUP_BY_CLAUSE).is_some() {
        return false;
    }
    let Some(list) = spec.child(SELECT_LIST) else { return false };
    let items: Vec<_> = list.children().filter(|i| i.kind() == SELECT_ITEM).collect();
    matches!(items.as_slice(), [item] if item.first_child().is_some_and(|e| call_name(e).as_deref() == Some("count")))
}
