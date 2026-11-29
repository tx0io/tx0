use tx0_rule::Context;
use tx0_rust::kind::BIN_EXPR;
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::{MethodCall, int_value, operation, unparen};

declare! {
    /// `v.len() < 0` is never true and `v.len() >= 0` always: a length or count is a
    /// `usize`, which cannot be negative. The check was meant to be something else, often
    /// `== 0` or `> 0`.
    ImpossibleLengthCheck, "impossible-length-check", Default, Warning, ["bug"],
    "a length is compared with zero in a way whose outcome is fixed"
}

/// Whether an expression is a call of `len()` or `count()` without arguments.
fn is_length(expr: SyntaxNode<'_>) -> bool {
    MethodCall::of(unparen(expr)).is_some_and(|c| (c.named("len") || c.named("count")) && c.arg_count() == 0)
}

impl ImpossibleLengthCheck {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            // Normalise to `length OP 0`.
            let operator = if is_length(op.left) && int_value(op.right) == Some(0) {
                op.operator
            } else if is_length(op.right) && int_value(op.left) == Some(0) {
                match op.operator {
                    "<" => ">",
                    ">" => "<",
                    "<=" => ">=",
                    ">=" => "<=",
                    other => other,
                }
            } else {
                continue;
            };
            let outcome = match operator {
                "<" => "false",
                ">=" => "true",
                _ => continue,
            };
            let text = one_line_cut(cx, expr);
            cx.report(expr, format!("`{text}` is always {outcome}, since a length is never negative")).emit();
        }
    }
}
