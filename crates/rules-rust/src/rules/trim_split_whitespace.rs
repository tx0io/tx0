use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `split_whitespace` never yields empty pieces, so `trim()` before it changes nothing.
    TrimSplitWhitespace, "trim-before-split-whitespace", Strict, Warning, ["style"],
    "a string is trimmed before `split_whitespace`, which skips leading and trailing whitespace anyway"
}

impl TrimSplitWhitespace {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("split_whitespace") {
                continue;
            }
            let Some(trim) = MethodCall::of(c.receiver) else { continue };
            if ["trim", "trim_start", "trim_end"].iter().any(|n| trim.named(n)) && trim.arg_count() == 0 {
                cx.report(call, "`split_whitespace` ignores the whitespace that `trim` removes").emit();
            }
        }
    }
}
