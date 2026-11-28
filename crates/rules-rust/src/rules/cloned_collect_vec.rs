use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `to_vec()` copies a slice into a new vector, using a bulk copy for `Copy` types.
    ClonedCollectVec, "iter-cloned-collect", Strict, Warning, ["performance"],
    "`.iter().cloned().collect::<Vec<_>>()` copies a slice element by element where `to_vec()` does it at once"
}

impl ClonedCollectVec {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("collect") {
                continue;
            }
            let into_vec = call.child(GENERIC_ARGS).is_some_and(|g| cx.text_of(g).contains("Vec"));
            let Some(cloned) = MethodCall::of(c.receiver) else { continue };
            let Some(iter) = MethodCall::of(cloned.receiver) else { continue };
            if into_vec && (cloned.named("cloned") || cloned.named("copied")) && iter.named("iter") {
                cx.report(call, "`to_vec()` copies the slice at once").emit();
            }
        }
    }
}
