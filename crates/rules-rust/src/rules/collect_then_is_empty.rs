use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `iter.collect::<Vec<_>>().is_empty()` allocates a vector to answer a question that
    /// `iter.next().is_none()` answers without one.
    CollectThenIsEmpty, "collect-to-check-empty", Strict, Warning, ["performance"],
    "an iterator is collected only to ask whether the result is empty"
}

impl CollectThenIsEmpty {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("is_empty") || c.arg_count() != 0 {
                continue;
            }
            let Some(collect) = MethodCall::of(c.receiver) else { continue };
            if collect.named("collect") {
                cx.report(call, "`.next().is_none()` answers this without collecting").emit();
            }
        }
    }
}
