use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CALL_EXPR, JOIN_CONDITION, SELECT_STMT, SUBQUERY, WHERE_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{call_args, call_name, is_aggregate_call};

/// `WHERE COUNT(*) > 1`: an aggregate in `WHERE` or a join condition. Rows are filtered
/// before they are grouped, so there is nothing to aggregate yet, and the database rejects
/// it. The condition belongs in `HAVING`.
pub(crate) struct AggregateInWhere(RuleInfo);

impl AggregateInWhere {
    pub(crate) fn new() -> Self {
        Self(info(
            "aggregate-in-where",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an aggregate function is used in `WHERE` or a join condition",
        ))
    }
}

impl Default for AggregateInWhere {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AggregateInWhere {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let clauses: Vec<SyntaxNode<'_>> =
            cx.nodes_of(WHERE_CLAUSE).chain(cx.nodes_of(JOIN_CONDITION)).collect();
        for clause in clauses {
            let mut stack: Vec<SyntaxNode<'_>> = clause.children().collect();
            while let Some(node) = stack.pop() {
                if node.kind() == SUBQUERY || node.kind() == SELECT_STMT {
                    continue;
                }
                if node.kind() == CALL_EXPR && is_aggregate_call(node) && !scalar_min_max(node) {
                    let name = call_name(node).unwrap_or_default();
                    super::report(
                        cx,
                        node,
                        format!("`{name}` aggregates groups, which do not exist yet here; use `HAVING`"),
                    )
                    .emit();
                    continue;
                }
                stack.extend(node.children());
            }
        }
    }
}

/// SQLite's `min(a, b)` and `max(a, b)` with several arguments are scalar functions.
pub(crate) fn scalar_min_max(call: SyntaxNode<'_>) -> bool {
    call_name(call).is_some_and(|n| n == "min" || n == "max") && call_args(call).len() > 1
}
