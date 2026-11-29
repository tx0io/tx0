use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, METHOD_CALL_EXPR};

use crate::syntax::{Call, MethodCall};

declare! {
    /// `mem::uninitialized()` and `MaybeUninit::uninit().assume_init()` produce a value from
    /// memory that was never written, which is undefined behaviour for almost every type:
    /// even reading an uninitialized integer is. `MaybeUninit` is meant to be written first
    /// and assumed initialized only after that.
    UninitializedMemory, "uninitialized-memory", Default, Error, ["bug", "security", "cwe-908"],
    "a value is made from uninitialized memory"
}

impl UninitializedMemory {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if Call::of(call).is_some_and(|c| c.path_ends_with(&["mem", "uninitialized"])) {
                cx.report(call, "`mem::uninitialized()` makes a value from memory that was never written")
                    .emit();
            }
        }
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("assume_init") {
                continue;
            }
            let uninit = Call::of(c.receiver).is_some_and(|r| r.path_ends_with(&["MaybeUninit", "uninit"]));
            if uninit {
                cx.report(
                    call,
                    "`assume_init` right after `uninit` claims memory is initialized that was never written",
                )
                .emit();
            }
        }
    }
}
