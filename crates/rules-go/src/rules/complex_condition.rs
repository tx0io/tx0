use tx0_config::{Level, Param, ParamValue, RuleInfo, Tier};
use tx0_go::kind::{AMP_AMP, BINARY_EXPR, PAREN_EXPR, PIPE_PIPE};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::operator;

/// `if a && b || c && !d || e && f`: a long chain of conditions is hard to read correctly,
/// especially when `&&` and `||` mix, and a mistake in it shows only for some inputs.
/// Naming the parts, as variables or small functions, says what each one means.
///
/// The operators are counted in the largest expression made only of `&&`, `||` and
/// parentheses around such expressions; an expression inside a call or a function literal
/// is counted on its own. The maximum is the parameter `max_operators`, 4 by default.
pub(crate) struct ComplexCondition(RuleInfo);

impl ComplexCondition {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "complex-condition",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a boolean expression chains more `&&` and `||` operators than the configured maximum",
        );
        info.params = vec![Param {
            name: "max_operators".to_owned(),
            default: ParamValue::Integer(4),
            description: "the most `&&` and `||` operators one expression may chain".to_owned(),
        }];
        Self(info)
    }
}

impl Default for ComplexCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComplexCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let max = usize::try_from(cx.integer("max_operators")).unwrap_or(usize::MAX);
        for expr in cx.nodes_of(BINARY_EXPR) {
            if !logical(expr) || part_of_larger(expr) {
                continue;
            }
            let count = count(expr);
            if count > max {
                cx.report(
                    expr,
                    format!("this condition chains {count} `&&` and `||` operators, more than {max}"),
                )
                .note("name the parts of the condition")
                .emit();
            }
        }
    }
}

fn logical(expr: SyntaxNode<'_>) -> bool {
    expr.kind() == BINARY_EXPR && matches!(operator(expr), Some(k) if k == AMP_AMP || k == PIPE_PIPE)
}

/// Whether a logical expression is an operand, possibly in parentheses, of a larger one.
fn part_of_larger(expr: SyntaxNode<'_>) -> bool {
    let mut node = expr;
    while let Some(parent) = node.parent() {
        if parent.kind() == PAREN_EXPR {
            node = parent;
            continue;
        }
        return logical(parent);
    }
    false
}

/// The `&&` and `||` operators of a chain.
fn count(expr: SyntaxNode<'_>) -> usize {
    let mut total = 0;
    let mut pending = vec![expr];
    while let Some(node) = pending.pop() {
        if node.kind() == PAREN_EXPR {
            pending.extend(node.children());
        } else if logical(node) {
            total += 1;
            pending.extend(node.children());
        }
    }
    total
}
