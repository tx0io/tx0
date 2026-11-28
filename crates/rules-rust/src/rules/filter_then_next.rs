use tx0_rule::Context;
use tx0_rust::kind::METHOD_CALL_EXPR;

use crate::syntax::MethodCall;

declare! {
    /// `.filter(p).next()` is `.find(p)`: both stop at the first match, but `find` says what
    /// is meant in one call.
    FilterThenNext, "filter-then-next", Strict, Note, ["style"],
    "`filter(..).next()` is called, which `find` does in one step"
}

impl FilterThenNext {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("next") || c.arg_count() != 0 {
                continue;
            }
            if MethodCall::of(c.receiver).is_some_and(|r| r.named("filter") && r.arg_count() == 1) {
                cx.report(call, "`filter(..).next()` is `find(..)`").emit();
            }
        }
    }
}
