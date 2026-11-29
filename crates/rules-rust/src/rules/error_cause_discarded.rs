use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// The original error says what went wrong. Replacing it with `|_|` keeps only the new
    /// message; carrying it as the source, or including it in the message, keeps the cause.
    ErrorCauseDiscarded, "error-cause-discarded", Strict, Warning, ["maintainability"],
    "`map_err(|_| ...)` replaces an error with another and drops the original, with its message and source"
}

impl ErrorCauseDiscarded {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("map_err") || c.arg_count() != 1 {
                continue;
            }
            let Some(closure) = c.arguments().next().filter(|a| a.kind() == CLOSURE_EXPR) else { continue };
            let Some(params) = closure.child(CLOSURE_PARAMS) else { continue };
            if params.descendants().any(|d| d.kind() == WILDCARD_PAT) {
                cx.report(call, "the original error is dropped")
                    .note("keep it as the source of the new error")
                    .emit();
            }
        }
    }
}
