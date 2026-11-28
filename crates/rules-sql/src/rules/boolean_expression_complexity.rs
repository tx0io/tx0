use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::{AND_KW, BINARY_EXPR, OR_KW, PAREN_EXPR};
use tx0_syntax::SyntaxNode;

use super::info_with;
use crate::syntax::binary;

/// A condition with many `AND` and `OR` operators is hard to get right; named parts, such
/// as a view or a variable, make it readable. The maximum number of operators in one
/// condition is the parameter `max`, 8 by default.
pub(crate) struct BooleanExpressionComplexity(RuleInfo);

impl BooleanExpressionComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "boolean-expression-complexity",
            Tier::Strict,
            &["maintainability"],
            "a condition combines more `AND` and `OR` operators than the configured maximum",
            &[("max", 8, "the most `AND` and `OR` operators in one condition")],
        ))
    }
}

impl Default for BooleanExpressionComplexity {
    fn default() -> Self {
        Self::new()
    }
}

fn is_logic(node: SyntaxNode<'_>) -> bool {
    binary(node).is_some_and(|b| b.op.kind() == AND_KW || b.op.kind() == OR_KW)
}

impl Rule for BooleanExpressionComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        for node in cx.nodes_of(BINARY_EXPR) {
            if !is_logic(node)
                || node
                    .ancestors()
                    .take_while(|a| a.kind() == BINARY_EXPR || a.kind() == PAREN_EXPR)
                    .any(is_logic)
            {
                continue;
            }
            let mut count = 0usize;
            let mut stack = vec![node];
            while let Some(n) = stack.pop() {
                if is_logic(n) {
                    count += 1;
                }
                if n.kind() == BINARY_EXPR || n.kind() == PAREN_EXPR {
                    stack.extend(n.children());
                }
            }
            if i64::try_from(count).unwrap_or(i64::MAX) > max {
                super::report(
                    cx,
                    node,
                    format!("this condition has {count} `AND`/`OR` operators, more than {max}"),
                )
                .emit();
            }
        }
    }
}
