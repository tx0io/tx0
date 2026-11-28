use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{CALL_EXPR, OVER_CLAUSE, SELECT_STMT, SUBQUERY, WHERE_CLAUSE};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::call_name;

/// `WHERE ROW_NUMBER() OVER (...) = 1`: window functions are computed after `WHERE`, so they
/// cannot filter rows there, and the database rejects it. The filter belongs in an outer
/// query over a subquery that computes the window function.
pub(crate) struct WindowFunctionInWhere(RuleInfo);

impl WindowFunctionInWhere {
    pub(crate) fn new() -> Self {
        Self(info(
            "window-function-in-where",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a window function is used in `WHERE`, where it cannot be computed",
        ))
    }
}

impl Default for WindowFunctionInWhere {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for WindowFunctionInWhere {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for clause in cx.nodes_of(WHERE_CLAUSE) {
            let mut stack: Vec<SyntaxNode<'_>> = clause.children().collect();
            while let Some(node) = stack.pop() {
                if node.kind() == SUBQUERY || node.kind() == SELECT_STMT {
                    continue;
                }
                if node.kind() == CALL_EXPR && node.child(OVER_CLAUSE).is_some() {
                    let name = call_name(node).unwrap_or_default();
                    super::report(
                        cx,
                        node,
                        format!(
                            "the window function `{name}` is computed after `WHERE`; filter in an outer query"
                        ),
                    )
                    .emit();
                    continue;
                }
                stack.extend(node.children());
            }
        }
    }
}
