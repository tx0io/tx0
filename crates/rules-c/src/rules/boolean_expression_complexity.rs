use tx0_c::kind::{AMP2, BINARY_EXPR, PAREN_EXPR, PIPE2, PREFIX_EXPR};
use tx0_config::{RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info_with};
use crate::scope::Scopes;
use crate::syntax::operation;

/// `a && b || c && !d && e || f`: a long chain of logical operators is hard to get right
/// and to read; named intermediate values or a helper function say what each part means.
/// The operators of one expression are counted through parentheses and negations, and the
/// maximum is the parameter `max`, 4 by default.
pub(crate) struct BooleanExpressionComplexity(RuleInfo);

impl BooleanExpressionComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "boolean-expression-complexity",
            Tier::Strict,
            &["maintainability"],
            "a condition joins more `&&` and `||` operators than the configured maximum",
            &[("max", 4, "the most `&&` and `||` operators one condition may join")],
        ))
    }
}

impl Default for BooleanExpressionComplexity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BooleanExpressionComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let max = cx.integer("max");
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !logical(expr) || outer_logical(expr) {
                continue;
            }
            let count = chain_size(expr);
            if i64::try_from(count).unwrap_or(i64::MAX) <= max || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, format!("this condition joins {count} `&&` and `||` operators, more than {max}"))
                .note("give parts of it names, or move it into a function")
                .emit();
        }
    }
}

fn logical(node: SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR && operation(node).is_some_and(|o| o.op() == AMP2 || o.op() == PIPE2)
}

/// Whether a logical operator is part of a larger chain: the nearest node above it that
/// is not a parenthesis or a negation is a logical operator.
fn outer_logical(node: SyntaxNode<'_>) -> bool {
    let mut current = node;
    while let Some(parent) = current.parent() {
        if logical(parent) {
            return true;
        }
        if parent.kind() != PAREN_EXPR && parent.kind() != PREFIX_EXPR {
            return false;
        }
        current = parent;
    }
    false
}

/// The number of logical operators in the chain below a node, through parentheses and
/// negations.
fn chain_size(top: SyntaxNode<'_>) -> usize {
    let mut count = 0;
    let mut stack = vec![top];
    while let Some(node) = stack.pop() {
        if logical(node) {
            count += 1;
        }
        if logical(node) || node.kind() == PAREN_EXPR || node.kind() == PREFIX_EXPR {
            stack.extend(node.children());
        }
    }
    count
}
