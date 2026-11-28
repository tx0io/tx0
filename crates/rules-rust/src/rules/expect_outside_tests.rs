use tx0_rule::Context;
use tx0_rust::kind::METHOD_CALL_EXPR;

use crate::syntax::{MethodCall, in_test};

declare! {
    /// `.expect("...")` panics on `None` or `Err`. It documents why the value is assumed to
    /// be there, but a library that panics takes the decision about failure away from its
    /// callers. For code that must not panic, this lists every place that can.
    ExpectOutsideTests, "expect-outside-tests", Strict, Note, ["smell"],
    "`expect()` is called outside tests"
}

impl ExpectOutsideTests {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("expect") || c.named("expect_err")) || c.arg_count() != 1 || in_test(cx, call) {
                continue;
            }
            cx.report(call, "`expect()` panics if the value is missing").emit();
        }
    }
}
