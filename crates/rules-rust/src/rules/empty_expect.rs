use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// The message of `expect` is what the panic shows. An empty one gives the reader nothing,
    /// and hides that the author had something to say.
    EmptyExpect, "expect-without-message", Strict, Warning, ["maintainability"],
    "`expect(\"\")` panics with an empty message, which says less than `unwrap()`"
}

impl EmptyExpect {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.named("expect")
                && c.arguments().next().and_then(string_literal).is_some_and(|m| m.trim().is_empty())
            {
                cx.report(call, "`expect` is given an empty message").emit();
            }
        }
    }
}
