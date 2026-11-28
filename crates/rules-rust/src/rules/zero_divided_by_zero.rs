use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `0.0 / 0.0` is NaN, and so is any comparison with it false. When NaN is meant,
    /// `f64::NAN` says so; when it is not, the division is a bug.
    ZeroDividedByZero, "zero-divided-by-zero", Default, Warning, ["bug"],
    "`0.0 / 0.0` is written to get NaN, which reads like a mistake"
}

impl ZeroDividedByZero {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BIN_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "/" {
                continue;
            }
            let zero = |e: tx0_syntax::SyntaxNode<'_>| {
                let e = unparen(e);
                e.kind() == LITERAL
                    && e.first_token().is_some_and(|t| {
                        t.kind() == FLOAT
                            && text(t)
                                .trim_end_matches("f64")
                                .trim_end_matches("f32")
                                .trim_end_matches('_')
                                .parse::<f64>()
                                == Ok(0.0)
                    })
            };
            if zero(op.left) && zero(op.right) {
                cx.report(expr, "`0.0 / 0.0` is NaN").note("write `f64::NAN` if NaN is meant").emit();
            }
        }
    }
}
