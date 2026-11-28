use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `block_on` runs a future to completion on the current thread. Inside an async function
    /// that thread belongs to the executor: with one worker, the inner future can wait for work
    /// that never gets scheduled, and Tokio panics outright. `.await` is the async way to wait.
    BlockOnInAsync, "block-on-in-async", Recommended, Warning, ["bug", "async"],
    "an async function blocks on another future with `block_on`, which can stall or deadlock the executor"
}

impl BlockOnInAsync {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR).chain(cx.nodes_of(METHOD_CALL_EXPR)) {
            let named = match call.kind() {
                CALL_EXPR => Call::of(call).is_some_and(|c| c.path_ends_with(&["block_on"])),
                _ => MethodCall::of(call).is_some_and(|c| c.named("block_on")),
            };
            if named && in_async(call) {
                cx.report(call, "`block_on` blocks an executor thread inside async code")
                    .note("`.await` the future instead")
                    .emit();
            }
        }
    }
}
