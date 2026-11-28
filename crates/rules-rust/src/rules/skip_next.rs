use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `nth(n)` skips `n` elements and returns the next one in a single call.
    SkipNext, "skip-then-next", Strict, Warning, ["style"],
    "`.skip(n).next()` is what `.nth(n)` does"
}

impl SkipNext {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("next") || c.arg_count() != 0 {
                continue;
            }
            let Some(inner) = MethodCall::of(c.receiver) else { continue };
            if inner.named("skip") && inner.arg_count() == 1 {
                cx.report(call, "`.skip(n).next()` is `.nth(n)`").emit();
            }
        }
    }
}
