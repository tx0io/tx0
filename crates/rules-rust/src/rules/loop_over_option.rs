use tx0_rule::Context;
use tx0_rust::kind::FOR_EXPR;

use crate::syntax::one_line_cut;
use crate::syntax::{MethodCall, unparen};

declare! {
    /// `for x in iter.next()` loops at most once: `next` returns an `Option`, which iterates
    /// over zero or one value. A `while let Some(x) = iter.next()` loop, or `for x in iter`,
    /// was meant. The same goes for `.ok()`, which turns a `Result` into an `Option`.
    LoopOverOption, "loop-over-option", Default, Warning, ["bug"],
    "a `for` loop iterates over the `Option` of `next()` or `ok()`"
}

impl LoopOverOption {
    fn run(cx: &mut Context<'_>) {
        for expr in cx.nodes_of(FOR_EXPR) {
            let Some(iterable) = expr.children().nth(1).map(unparen) else { continue };
            let Some(call) = MethodCall::of(iterable) else { continue };
            if (call.named("next") || call.named("ok")) && call.arg_count() == 0 {
                let text = one_line_cut(cx, iterable);
                cx.report(iterable, format!("`{text}` is an `Option`, so this loop runs at most once"))
                    .note("use `while let Some(x) = ...` or iterate over the iterator itself")
                    .emit();
            }
        }
    }
}
