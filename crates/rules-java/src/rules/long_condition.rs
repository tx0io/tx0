use tx0_config::{Level, ParamValue, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, PAREN_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::metrics::logical;
use super::support::{info_with, limit};

/// A boolean expression joined by many `&&` and `||` is hard to read and to get right; a
/// few well-named variables or a method for part of it make the intent clear.
///
/// The operators of one expression are counted through parentheses, up to a lambda, a
/// method call or anything else that starts a new expression. Expressions with more than
/// the parameter `max` operators, 4 by default, are reported once, at the outermost
/// operator.
pub(crate) struct LongCondition(RuleInfo);

impl LongCondition {
    pub(crate) fn new() -> Self {
        Self(info_with(
            "long-boolean-expression",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a boolean expression joins more conditions with `&&` and `||` than the limit",
            &[("max", ParamValue::Integer(4), "the most `&&` and `||` operators an expression may have")],
        ))
    }
}

impl Default for LongCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LongCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = limit(cx, "max");
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            if logical(expr).is_none() || outer(expr).is_some_and(|p| logical(p).is_some()) {
                continue;
            }
            let count = operators(expr);
            if count > max {
                found.push((expr, count));
            }
        }
        for (expr, count) in found {
            cx.report(expr, format!("this condition has {count} `&&` and `||` operators, more than {max}"))
                .emit();
        }
    }
}

/// The node an expression is part of, past parentheses.
fn outer(expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = expr.parent()?;
    while node.kind() == PAREN_EXPR {
        node = node.parent()?;
    }
    Some(node)
}

/// The logical operators in an expression, through parentheses and nested logical
/// operators.
fn operators(expr: SyntaxNode<'_>) -> usize {
    let mut count = 0;
    let mut stack = vec![expr];
    while let Some(node) = stack.pop() {
        count += 1;
        for child in node.children() {
            let mut inner = child;
            while inner.kind() == PAREN_EXPR {
                match inner.first_child() {
                    Some(c) => inner = c,
                    None => break,
                }
            }
            if logical(inner).is_some() {
                stack.push(inner);
            }
        }
    }
    count
}
