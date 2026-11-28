use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `contains_key` answers the question that `get(..).is_some()` asks through a detour.
    GetIsSome, "get-then-is-some", Strict, Warning, ["style"],
    "`map.get(&k).is_some()` asks for a value only to check that the key exists, which `contains_key` says"
}

impl GetIsSome {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("is_some") || c.named("is_none")) || c.arg_count() != 0 {
                continue;
            }
            let Some(get) = MethodCall::of(c.receiver) else { continue };
            let Some(key) = get.arguments().next() else { continue };
            // Slices are indexed with numbers; a reference to a key is a map lookup.
            if get.named("get") && get.arg_count() == 1 && key.kind() == REF_EXPR {
                cx.report(call, "`contains_key` checks this directly").emit();
            }
        }
    }
}
