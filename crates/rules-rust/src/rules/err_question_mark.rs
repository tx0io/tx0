use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Err(x)?` builds an error only to have `?` take it apart and return it. Writing the
    /// `return` makes the early exit visible.
    ErrQuestionMark, "err-with-question-mark", Strict, Warning, ["style"],
    "`Err(e)?` returns an error through `?`, where `return Err(e.into())` says it directly"
}

impl ErrQuestionMark {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(TRY_EXPR) {
            let Some(inner) = expr.first_child().and_then(Call::of) else { continue };
            if inner.path().as_deref() == Some("Err") {
                cx.report(expr, "`Err(..)?` always returns; write the `return`").emit();
            }
        }
    }
}
