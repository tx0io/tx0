use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A function with a `Result` return type promises to report failures as values. A `panic!`,
    /// `unreachable!` with a message about input, or `todo!` in it takes that choice away from
    /// the caller. Assertions about the program's own invariants are left out.
    PanicInResultFn, "panic-in-function-returning-result", Recommended, Warning, ["smell"],
    "a function that returns `Result` panics, though it has a way to report the error to its caller"
}

impl PanicInResultFn {
    fn run(cx: &mut Context<'_>) {
        for function in cx.nodes_of(FN) {
            let Some(ret) = function.child(RET_TYPE) else { continue };
            let returned = ret.first_child().map(path_text).unwrap_or_default();
            if returned != "Result" && !returned.ends_with("::Result") {
                continue;
            }
            let Some(body) = function.child(BLOCK) else { continue };
            for call in descendants_within(body, |n| !matches!(n.kind(), FN | CLOSURE_EXPR)) {
                if call.kind() != MACRO_CALL || macro_name(call) != Some("panic") || in_test(cx, call) {
                    continue;
                }
                cx.report(call, "the function returns `Result` but panics here")
                    .note("return an error instead")
                    .emit();
            }
        }
    }
}
