use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `any(p)` answers whether an element matches without producing it, and reads as the
    /// question that is asked. `is_none()` after a search is `!any(p)`.
    FindIsSome, "search-then-is-some", Strict, Warning, ["performance"],
    "`.find(p).is_some()` or `.position(p).is_some()` asks for an element only to check that one exists"
}

impl FindIsSome {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("is_some") || c.named("is_none")) || c.arg_count() != 0 {
                continue;
            }
            let Some(inner) = MethodCall::of(c.receiver) else { continue };
            if !(inner.named("find") || inner.named("position") || inner.named("rposition"))
                || inner.arg_count() != 1
            {
                continue;
            }
            // `str::find` takes a pattern, and `contains` is the equivalent there.
            let Some(arg) = inner.arguments().next() else { continue };
            if arg.kind() != CLOSURE_EXPR {
                continue;
            }
            let better = if c.named("is_some") { "any(..)" } else { "!any(..)" };
            cx.report(call, format!("`{better}` says whether an element matches")).emit();
        }
    }
}
