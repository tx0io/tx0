use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `find_map` stops at the first element for which the closure returns `Some`, which is what
    /// `filter_map(..).next()` does in two calls.
    FilterMapNext, "filter-map-then-next", Strict, Warning, ["style"],
    "`.filter_map(f).next()` is what `.find_map(f)` does"
}

impl FilterMapNext {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("next") || c.arg_count() != 0 {
                continue;
            }
            let Some(inner) = MethodCall::of(c.receiver) else { continue };
            if inner.named("filter_map") {
                cx.report(call, "`.filter_map(..).next()` is `.find_map(..)`").emit();
            }
        }
    }
}
