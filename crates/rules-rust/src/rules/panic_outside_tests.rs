use tx0_rule::Context;
use tx0_rust::kind::MACRO_CALL;

use crate::syntax::{in_test, macro_name};

declare! {
    /// `panic!` ends the thread, and in a library takes the decision about failure away from
    /// the caller. Returning an error lets the caller decide. This lists every `panic!` and
    /// `unimplemented!` outside tests.
    PanicOutsideTests, "panic-outside-tests", Strict, Note, ["smell"],
    "`panic!` or `unimplemented!` is invoked outside tests"
}

impl PanicOutsideTests {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(MACRO_CALL) {
            let Some(name) = macro_name(call) else { continue };
            if (name == "panic" || name == "unimplemented") && !in_test(cx, call) {
                cx.report(call, format!("`{name}!` ends the thread instead of returning an error")).emit();
            }
        }
    }
}
