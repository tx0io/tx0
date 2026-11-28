use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A condition variable may wake a waiter without a notification, and another thread may
    /// change the state between the notification and the wakeup. The standard library's
    /// documentation therefore waits in a loop that rechecks the condition, or uses
    /// `wait_while`.
    CondvarWithoutLoop, "condvar-wait-outside-loop", Recommended, Warning, ["bug", "concurrency"],
    "`Condvar::wait` is called outside a loop, so a spurious wakeup continues as if the condition held"
}

impl CondvarWithoutLoop {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("wait") || c.named("wait_timeout")) || c.arg_count() == 0 {
                continue;
            }
            let receiver = cx.text_of(c.receiver).to_ascii_lowercase();
            if !(receiver.contains("cvar") || receiver.contains("condvar") || receiver.contains("cond")) {
                continue;
            }
            let looped = call
                .ancestors()
                .take_while(|a| !matches!(a.kind(), FN | CLOSURE_EXPR))
                .any(|a| matches!(a.kind(), WHILE_EXPR | LOOP_EXPR | FOR_EXPR));
            if !looped {
                cx.report(call, "the wait is not in a loop that rechecks the condition")
                    .note("loop on the condition, or use `wait_while`")
                    .emit();
            }
        }
    }
}
