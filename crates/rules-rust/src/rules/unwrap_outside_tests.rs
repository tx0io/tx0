use tx0_rule::Context;
use tx0_rust::kind::METHOD_CALL_EXPR;

use crate::syntax::{MethodCall, in_test};

declare! {
    /// `.unwrap()` panics on `None` or `Err` with a message that says nothing about what
    /// went wrong. Outside tests, a panic is a crash for the caller; returning the error,
    /// `?`, or `.expect("why this cannot fail")` say more.
    UnwrapOutsideTests, "unwrap-outside-tests", Recommended, Note, ["smell"],
    "`unwrap()` is called outside tests"
}

impl UnwrapOutsideTests {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("unwrap") || c.named("unwrap_err")) || c.arg_count() != 0 || in_test(cx, call) {
                continue;
            }
            cx.report(call, "`unwrap()` panics without saying why")
                .note("return the error, or use `expect` with the reason it cannot fail")
                .emit();
        }
    }
}
