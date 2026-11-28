use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{GROUP_BY_CLAUSE, ORDER_BY_CLAUSE, ORDER_ITEM};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::integer;

/// `ORDER BY 2` and `GROUP BY 1` refer to columns by their position in the select list,
/// so adding or moving a column silently changes the sort or the grouping.
pub(crate) struct PositionalReference(RuleInfo);

impl PositionalReference {
    pub(crate) fn new() -> Self {
        Self(info(
            "positional-reference",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "`ORDER BY` or `GROUP BY` refers to a column by its position",
        ))
    }
}

impl Default for PositionalReference {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for PositionalReference {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found: Vec<SyntaxNode<'_>> = Vec::new();
        for order in cx.nodes_of(ORDER_BY_CLAUSE) {
            found.extend(
                order
                    .children()
                    .filter(|i| i.kind() == ORDER_ITEM)
                    .filter_map(tx0_syntax::SyntaxNode::first_child)
                    .filter(|e| integer(*e).is_some()),
            );
        }
        for group in cx.nodes_of(GROUP_BY_CLAUSE) {
            found.extend(group.children().filter(|e| integer(*e).is_some()));
        }
        for position in found {
            super::report(cx, position, "a column position; name the column instead").emit();
        }
    }
}
