use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::Dialect;
use tx0_sql::kind::{CALL_EXPR, SELECT_STMT, SUBQUERY};
use tx0_syntax::SyntaxNode;

use super::aggregate_in_where::scalar_min_max;
use super::info;
use crate::syntax::{call_args, call_name, dialect, is_aggregate_call};

/// `SUM(COUNT(*))`: an aggregate inside another aggregate of the same query. Each group
/// gives one value, so there is nothing for the outer aggregate to combine, and PostgreSQL,
/// MySQL, SQL Server and SQLite reject it. A subquery or a window function says what was
/// meant. Oracle, which allows one level of nesting with `GROUP BY`, is left alone.
pub(crate) struct NestedAggregate(RuleInfo);

impl NestedAggregate {
    pub(crate) fn new() -> Self {
        Self(info(
            "nested-aggregate",
            Tier::Default,
            Level::Error,
            &["bug"],
            "an aggregate function is applied to another aggregate of the same query",
        ))
    }
}

impl Default for NestedAggregate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NestedAggregate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if dialect(cx.tree().root()) == Dialect::PlSql {
            return;
        }
        for call in cx.nodes_of(CALL_EXPR) {
            if !is_aggregate_call(call) || scalar_min_max(call) {
                continue;
            }
            let mut stack: Vec<SyntaxNode<'_>> = call_args(call);
            while let Some(node) = stack.pop() {
                if node.kind() == SUBQUERY || node.kind() == SELECT_STMT {
                    continue;
                }
                if is_aggregate_call(node) && !scalar_min_max(node) {
                    let outer = call_name(call).unwrap_or_default();
                    let inner = call_name(node).unwrap_or_default();
                    super::report(
                        cx,
                        node,
                        format!("`{inner}` inside `{outer}` aggregates twice in one query"),
                    )
                    .emit();
                    break;
                }
                stack.extend(node.children());
            }
        }
    }
}
