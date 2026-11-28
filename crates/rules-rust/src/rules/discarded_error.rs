use tx0_rule::Context;
use tx0_rust::kind::{EXPR_STMT, METHOD_CALL_EXPR};

use crate::syntax::MethodCall;
use crate::syntax::one_line_cut;

declare! {
    /// `result.ok();` as a statement turns an error into `None` and throws it away, which
    /// silences the compiler's warning about an unused `Result` without handling anything.
    /// `let _ = result;` says that the error is ignored on purpose; handling it is better.
    DiscardedError, "discarded-error", Strict, Note, ["smell"],
    "`.ok()` is called on a result only to throw the error away"
}

impl DiscardedError {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("ok") || c.arg_count() != 0 || call.parent().is_none_or(|p| p.kind() != EXPR_STMT) {
                continue;
            }
            let text = one_line_cut(cx, c.receiver);
            cx.report(call, format!("the error of `{text}` is thrown away"))
                .note("handle the error, or write `let _ = ...;` to show it is ignored on purpose")
                .emit();
        }
    }
}
