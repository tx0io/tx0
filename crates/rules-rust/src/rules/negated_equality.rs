use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `!(a == b)` is `a != b`, and `!(a != b)` is `a == b`.
    NegatedEquality, "negated-equality", Strict, Warning, ["style"],
    "`!(a == b)` or `!(a != b)` negates a comparison that has a negated form"
}

impl NegatedEquality {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(PREFIX_EXPR) {
            if expr.first_token().is_none_or(|t| t.kind() != BANG) {
                continue;
            }
            let Some(paren) = expr.first_child().filter(|c| c.kind() == PAREN_EXPR) else { continue };
            let Some(inner) = paren.first_child() else { continue };
            let Some(op) = operation(inner) else { continue };
            let flipped = match op.operator {
                "==" => "!=",
                "!=" => "==",
                _ => continue,
            };
            let replacement = format!("{} {flipped} {}", cx.text_of(op.left), cx.text_of(op.right));
            cx.report(expr, format!("`{flipped}` says this without the negation"))
                .fix(
                    tx0_diagnostics::Applicability::Safe,
                    format!("use `{flipped}`"),
                    vec![tx0_rule::replace(expr, replacement)],
                )
                .emit();
        }
    }
}
