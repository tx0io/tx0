use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Slices, vectors and maps store their length; counting the elements of their iterator
    /// gives the same number by walking them.
    IterCountLen, "iter-count-for-len", Strict, Warning, ["performance"],
    "`.iter().count()` walks a collection to count what `.len()` knows"
}

impl IterCountLen {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("count") || c.arg_count() != 0 {
                continue;
            }
            let Some(iter) = MethodCall::of(c.receiver) else { continue };
            if (iter.named("iter") || iter.named("iter_mut") || iter.named("into_iter"))
                && iter.arg_count() == 0
            {
                cx.report(call, "`len()` gives the number of elements directly").emit();
            }
        }
    }
}
