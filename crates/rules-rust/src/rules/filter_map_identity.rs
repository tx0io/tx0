use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// A closure that returns its argument unchanged turns `filter_map` and `flat_map` into
    /// `flatten`.
    FilterMapIdentity, "flatten-by-identity-closure", Strict, Warning, ["style"],
    "`filter_map(|x| x)` or `flat_map(|x| x)` passes each element through, which `flatten()` does"
}

impl FilterMapIdentity {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("filter_map") || c.named("flat_map")) || c.arg_count() != 1 {
                continue;
            }
            let Some((param, body)) = super::map_clone_closure::closure_of(c) else { continue };
            if simple_name(body) == Some(param) {
                cx.report(call, format!("`{}` with an identity closure is `flatten()`", text(c.name))).emit();
            }
        }
    }
}
