use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A closure that only panics turns `unwrap_or_else` into `expect`, which also shows the
    /// error when there is one.
    UnwrapOrElsePanic, "unwrap-or-else-panic", Strict, Warning, ["style"],
    "`unwrap_or_else(|_| panic!(..))` spells out what `expect(..)` does"
}

impl UnwrapOrElsePanic {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("unwrap_or_else") {
                continue;
            }
            let Some(closure) = c.arguments().next().filter(|a| a.kind() == CLOSURE_EXPR) else { continue };
            let Some(body) = closure.children().last() else { continue };
            let body = if body.kind() == BLOCK_EXPR || body.kind() == BLOCK {
                body.descendants()
                    .find(|d| d.kind() == MACRO_CALL)
                    .filter(|_| cx.text_of(body).matches(';').count() <= 1)
            } else {
                Some(body)
            };
            if body.is_some_and(|b| {
                b.kind() == MACRO_CALL && macro_name(b) == Some("panic") && !cx.text_of(b).contains('{')
            }) {
                cx.report(call, "`expect` panics with a message and shows the error").emit();
            }
        }
    }
}
