use tx0_rule::Context;
use tx0_rust::kind::METHOD_CALL_EXPR;

use crate::syntax::MethodCall;

declare! {
    /// `.collect::<Vec<_>>().len()` allocates a vector only to count its items; `.count()`
    /// counts without allocating. The same holds for `is_empty`, which `.next().is_none()`
    /// answers.
    CollectThenCount, "collect-then-count", Strict, Note, ["performance"],
    "an iterator is collected only to take the length of the result"
}

impl CollectThenCount {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("len") || c.named("is_empty")) || c.arg_count() != 0 {
                continue;
            }
            if MethodCall::of(c.receiver).is_some_and(|r| r.named("collect") && r.arg_count() == 0) {
                cx.report(call, "the collection is built only to be measured")
                    .note("use `count()` on the iterator")
                    .emit();
            }
        }
    }
}
