use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `chars().nth(i)` decodes `i` characters to find one, so a loop over `i` takes quadratic
    /// time. Iterating `chars()` once, or `char_indices()`, visits each character a single time.
    CharsNthInLoop, "chars-nth-in-loop", Recommended, Warning, ["performance"],
    "`s.chars().nth(i)` is called in a loop, which walks the string from the start on every pass"
}

impl CharsNthInLoop {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("nth") || c.arg_count() != 1 || c.arguments().next().and_then(int_value).is_some() {
                continue;
            }
            let Some(chars) = MethodCall::of(c.receiver) else { continue };
            if !(chars.named("chars") || chars.named("bytes")) {
                continue;
            }
            let in_loop = call
                .ancestors()
                .take_while(|a| !matches!(a.kind(), FN | CLOSURE_EXPR))
                .any(|a| matches!(a.kind(), FOR_EXPR | WHILE_EXPR | LOOP_EXPR));
            if in_loop {
                cx.report(
                    call,
                    format!("`{}().nth(..)` walks from the start on every pass", text(chars.name)),
                )
                .emit();
            }
        }
    }
}
