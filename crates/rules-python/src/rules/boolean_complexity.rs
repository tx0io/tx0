use tx0_config::{RuleInfo, Tier};
use tx0_python::kind::{AND_KW, BINARY_EXPR, OR_KW, PAREN_EXPR, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::limited;

/// A condition joined from many parts with `and` and `or` is hard to read and easy to get
/// wrong, and naming its parts, in variables or small functions, says what it means.
/// Counted are the `and` and `or` operators of one expression, through parentheses and
/// `not`; the finding is on the outermost one.
///
/// The limit is the parameter `max`, 4 operators by default.
pub(crate) struct BooleanComplexity(RuleInfo);

impl BooleanComplexity {
    pub(crate) fn new() -> Self {
        Self(limited(
            "boolean-complexity",
            Tier::Strict,
            "an expression joins more conditions with `and` and `or` than the limit",
            "max",
            4,
            "the most `and` and `or` operators one expression may have",
        ))
    }
}

impl Default for BooleanComplexity {
    fn default() -> Self {
        Self::new()
    }
}

fn is_logical(node: SyntaxNode<'_>) -> bool {
    node.kind() == BINARY_EXPR && (node.child_token(AND_KW).is_some() || node.child_token(OR_KW).is_some())
}

/// Whether a node is part of a larger logical expression.
fn is_inner(node: SyntaxNode<'_>) -> bool {
    let mut at = node;
    while let Some(parent) = at.parent() {
        match parent.kind() {
            k if k == PAREN_EXPR
                || (k == UNARY_EXPR && parent.child_token(tx0_python::kind::NOT_KW).is_some()) =>
            {
                at = parent;
            }
            _ => return is_logical(parent),
        }
    }
    false
}

/// The `and` and `or` operators of a logical expression, through parentheses and `not`. A
/// work list instead of recursion: a chain of n operands is a tree n levels deep.
fn operators(node: SyntaxNode<'_>) -> usize {
    let mut count = 0;
    let mut work = vec![node];
    while let Some(node) = work.pop() {
        let node = crate::syntax::unparen(node);
        if node.kind() == UNARY_EXPR && node.child_token(tx0_python::kind::NOT_KW).is_some() {
            work.extend(node.first_child());
        } else if is_logical(node) {
            count += 1;
            work.extend(node.children());
        }
    }
    count
}

impl Rule for BooleanComplexity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let limit = usize::try_from(cx.integer("max")).unwrap_or(usize::MAX);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !is_logical(expr) || is_inner(expr) {
                continue;
            }
            let count = operators(expr);
            if count <= limit {
                continue;
            }
            // The finding is on the operator, which stays the same when the operands are
            // reformatted.
            let Some(op) = expr.child_token(AND_KW).or_else(|| expr.child_token(OR_KW)) else { continue };
            let range = op.text_range();
            cx.report_span(
                tx0_diagnostics::Span::new(range.start, range.end),
                crate::symbol(expr),
                format!(
                    "this expression has {count} `and` and `or` operators, more than the limit of {limit}"
                ),
            )
            .note("name its parts in variables or small functions")
            .emit();
        }
    }
}
