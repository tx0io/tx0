use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `x * -1` is `-x`.
    MultiplyByMinusOne, "multiply-by-minus-one", Strict, Warning, ["style"],
    "a value is multiplied by -1 where the negation operator says it directly"
}

impl MultiplyByMinusOne {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "*" {
                continue;
            }
            let minus_one = |e: tx0_syntax::SyntaxNode<'_>| {
                let e = unparen(e);
                e.kind() == PREFIX_EXPR
                    && e.first_token().is_some_and(|t| t.kind() == MINUS)
                    && e.first_child().and_then(int_value) == Some(1)
            };
            if minus_one(op.left) || minus_one(op.right) {
                cx.report(expr, "multiplying by -1 is negation").emit();
            }
        }
    }
}
