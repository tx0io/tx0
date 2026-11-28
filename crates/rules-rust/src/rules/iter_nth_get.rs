use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// For slices and vectors `get(i)` is a direct lookup; `iter().nth(i)` builds an iterator to
    /// reach the same element.
    IterNthGet, "iter-nth-for-get", Strict, Warning, ["style"],
    "`.iter().nth(i)` looks up an element where `.get(i)` indexes directly"
}

impl IterNthGet {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("nth") || c.arg_count() != 1 {
                continue;
            }
            let Some(iter) = MethodCall::of(c.receiver) else { continue };
            if (iter.named("iter") || iter.named("iter_mut")) && iter.arg_count() == 0 {
                let better = if iter.named("iter") { "get" } else { "get_mut" };
                cx.report(call, format!("`.{better}(..)` indexes directly")).emit();
            }
        }
    }
}
