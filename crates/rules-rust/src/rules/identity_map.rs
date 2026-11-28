use tx0_rule::Context;
use tx0_rust::kind::{CLOSURE_EXPR, CLOSURE_PARAMS, IDENT_PAT, NAME, PARAM};

use crate::syntax::{MethodCall, simple_name, unparen};

declare! {
    /// `.map(|x| x)` passes every item through unchanged. It does nothing but cost a closure
    /// call per item, and usually marks a transformation that was never written.
    IdentityMap, "identity-map", Strict, Note, ["smell"],
    "`map` is called with a closure that returns its argument"
}

impl IdentityMap {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(tx0_rust::kind::METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("map") || c.named("map_err")) || c.arg_count() != 1 {
                continue;
            }
            let Some(closure) = c.arguments().next().map(unparen).filter(|a| a.kind() == CLOSURE_EXPR) else {
                continue;
            };
            let Some(params) = closure.child(CLOSURE_PARAMS) else { continue };
            let list: Vec<_> = params.children().filter(|p| p.kind() == PARAM).collect();
            let [param] = list.as_slice() else { continue };
            let Some(pattern) =
                param.first_child().filter(|p| p.kind() == IDENT_PAT && p.children().count() == 1)
            else {
                continue;
            };
            if param.children().count() != 1 {
                continue;
            }
            let Some(name) = pattern.child(NAME) else { continue };
            let Some(body) = closure.children().last() else { continue };
            if simple_name(unparen(body)).is_some_and(|b| b.as_bytes() == name.text()) {
                cx.report(call, "this `map` returns every item unchanged").emit();
            }
        }
    }
}
