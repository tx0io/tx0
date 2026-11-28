use tx0_config::{RuleInfo, Tier};
use tx0_php::kind::{AMP2, AND_KW, BINARY_EXPR, OR_KW, PAREN_EXPR, PIPE2, XOR_KW};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info_with;

/// A condition with many `&&`, `||`, `and`, `or` and `xor` is hard to read and to get
/// right. Each outermost such expression is measured by its number of these operators;
/// the maximum is the parameter `max`, 4 by default.
pub(crate) struct BooleanExpressionComplexity(RuleInfo);

impl BooleanExpressionComplexity {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "boolean-expression-complexity",
            Tier::Strict,
            &["maintainability"],
            "a boolean expression has more logical operators than the configured maximum",
            &[("max", 4, "the most logical operators an expression may have")],
        ))
    }
}

fn logical(node: SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR
        && node
            .child_tokens()
            .next()
            .is_some_and(|t| matches!(t.kind(), AMP2 | PIPE2 | AND_KW | OR_KW | XOR_KW))
}

/// The logical operators of an expression and of the logical operands in it, counted
/// with a work list so that long chains cannot exhaust the stack.
fn count(node: SyntaxNode<'_>) -> usize {
    let mut total = 0;
    let mut work = vec![node];
    while let Some(node) = work.pop() {
        let node = crate::syntax::unparen(node);
        if logical(node) {
            total += 1;
            work.extend(node.children());
        }
    }
    total
}

impl Rule for BooleanExpressionComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = cx.integer("max");
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !logical(expr) {
                continue;
            }
            let mut up = expr.parent();
            while let Some(p) = up.filter(|p| p.kind() == PAREN_EXPR) {
                up = p.parent();
            }
            if up.is_some_and(logical) {
                continue;
            }
            let n = count(expr);
            if i64::try_from(n).unwrap_or(i64::MAX) > max {
                found.push((expr, n));
            }
        }
        for (expr, n) in found {
            cx.report(expr, format!("this expression has {n} logical operators, more than {max}"))
                .note("name parts of it with variables or functions")
                .emit();
        }
    }
}
