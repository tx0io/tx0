use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `.map_err(|e| e)` does nothing; it is usually left over from removing a conversion.
    IdentityMapErr, "map-err-identity", Strict, Warning, ["style"],
    "`map_err(|e| e)` maps an error to itself"
}

impl IdentityMapErr {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("map_err") || c.arg_count() != 1 {
                continue;
            }
            let Some(closure) = c.arguments().next().filter(|a| a.kind() == CLOSURE_EXPR) else { continue };
            let Some(params) = closure.child(CLOSURE_PARAMS) else { continue };
            let names: Vec<_> = params.descendants().filter(|n| n.kind() == NAME).collect();
            let [param] = names.as_slice() else { continue };
            let Some(body) = closure.children().last() else { continue };
            if simple_name(body).is_some_and(|b| param.first_token().is_some_and(|t| text(t) == b)) {
                cx.report(call, "`map_err` maps the error to itself").emit();
            }
        }
    }
}
