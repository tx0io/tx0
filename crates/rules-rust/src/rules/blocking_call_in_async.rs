use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, METHOD_CALL_EXPR};

use crate::syntax::{Call, MethodCall, in_async};

declare! {
    /// `std::thread::sleep` and `block_on` in an async body block the executor's thread:
    /// every other task scheduled on it stops until they return, and `block_on` inside a
    /// runtime can deadlock or panic. The runtime's own sleep, and `.await`, keep the thread
    /// free.
    BlockingCallInAsync, "blocking-call-in-async", Recommended, Warning, ["bug", "concurrency", "performance"],
    "an async body calls `thread::sleep` or `block_on`, which block the executor"
}

impl BlockingCallInAsync {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            let Some(path) = c.path() else { continue };
            let what = if path == "thread::sleep" || path.ends_with("std::thread::sleep") {
                "`thread::sleep`"
            } else if path.ends_with("block_on") {
                "`block_on`"
            } else {
                continue;
            };
            if in_async(call) {
                cx.report(call, format!("{what} blocks the executor's thread")).emit();
            }
        }
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            if MethodCall::of(call).is_some_and(|c| c.named("block_on")) && in_async(call) {
                cx.report(call, "`block_on` blocks the executor's thread").emit();
            }
        }
    }
}
