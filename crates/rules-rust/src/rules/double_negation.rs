use crate::syntax::one_line_cut;
use tx0_rule::Context;
use tx0_rust::kind::{BANG, MINUS, PREFIX_EXPR};

declare! {
    /// `!!x` is `x` for a `bool`, and `- -x` is `x`: two negations cancel. Written on
    /// purpose it is noise; by accident it hides a missing operand.
    DoubleNegation, "double-negation", Recommended, Warning, ["smell"],
    "a negation is applied directly to a negation"
}

impl DoubleNegation {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(PREFIX_EXPR) {
            let Some(op) = expr.first_token() else { continue };
            if op.kind() != BANG && op.kind() != MINUS {
                continue;
            }
            let Some(inner) = expr.first_child() else { continue };
            if inner.kind() != PREFIX_EXPR || inner.first_token().is_none_or(|t| t.kind() != op.kind()) {
                continue;
            }
            if expr.parent().is_some_and(|p| {
                p.kind() == PREFIX_EXPR && p.first_token().is_some_and(|t| t.kind() == op.kind())
            }) {
                continue;
            }
            let text = one_line_cut(cx, expr);
            cx.report(expr, format!("`{text}` negates twice")).emit();
        }
    }
}
