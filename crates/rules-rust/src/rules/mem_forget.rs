use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `mem::forget(x)` keeps `Drop` from running: files stay open, locks stay held and memory
    /// is never freed. Where that is intended, `ManuallyDrop` states it in the type.
    MemForget, "mem-forget", Recommended, Warning, ["smell", "resource"],
    "`std::mem::forget` drops a value without running its destructor, which leaks it"
}

impl MemForget {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if c.path_ends_with(&["mem", "forget"]) || c.path().as_deref() == Some("forget") {
                cx.report(call, "`forget` skips the destructor and leaks the value")
                    .note("use `ManuallyDrop` if keeping the value alive is the point")
                    .emit();
            }
        }
    }
}
