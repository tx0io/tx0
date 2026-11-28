use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `Option<String>` to `Option<&str>` is `as_deref()`; mapping by hand says the same at
    /// length.
    AsDerefByHand, "as-deref-by-hand", Strict, Warning, ["style"],
    "`.as_ref().map(|s| s.as_str())` spells out `.as_deref()`"
}

impl AsDerefByHand {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("map") {
                continue;
            }
            let Some(as_ref) = MethodCall::of(c.receiver) else { continue };
            if !as_ref.named("as_ref") || as_ref.arg_count() != 0 {
                continue;
            }
            let Some((param, body)) = super::map_clone_closure::closure_of(c) else { continue };
            let Some(inner) = MethodCall::of(body) else { continue };
            let deref = ["as_str", "as_slice", "as_path", "deref"].iter().any(|n| inner.named(n));
            if deref && inner.arg_count() == 0 && simple_name(inner.receiver) == Some(param) {
                cx.report(call, "`.as_deref()` says this directly").emit();
            }
        }
    }
}
