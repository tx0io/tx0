use tx0_rule::Context;
use tx0_rust::kind::{BIN_EXPR, FLOAT, LITERAL};
use tx0_syntax::SyntaxNode;

use crate::syntax::{operation, text, unparen};

declare! {
    /// `x == 0.1` is rarely true after arithmetic: most decimal fractions have no exact
    /// binary representation, and rounding errors accumulate. A tolerance, as
    /// `(x - 0.1).abs() < 1e-9`, states what is meant. Comparisons with literals that are
    /// exact in binary, as `0.0`, `1.0` or `0.5`, are left alone.
    FloatLiteralEquality, "float-literal-equality", Strict, Warning, ["bug"],
    "a float is compared for equality with an inexact literal"
}

/// Whether a float literal has no exact binary value: its fraction, in decimal, is not a
/// sum of a few powers of two.
fn inexact(expr: SyntaxNode<'_>) -> Option<String> {
    let expr = unparen(expr);
    if expr.kind() != LITERAL {
        return None;
    }
    let token = expr.first_token()?;
    if token.kind() != FLOAT {
        return None;
    }
    let raw = text(token).replace('_', "");
    let number = raw.trim_end_matches("f64").trim_end_matches("f32");
    let value: f64 = number.parse().ok()?;
    let scaled = value * 1024.0;
    (scaled.fract() != 0.0).then(|| number.to_owned())
}

impl FloatLiteralEquality {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let Some(literal) = inexact(op.right).or_else(|| inexact(op.left)) else { continue };
            cx.report(expr, format!("`{literal}` has no exact binary value, so this equality is fragile"))
                .note("compare with a tolerance")
                .emit();
        }
    }
}
