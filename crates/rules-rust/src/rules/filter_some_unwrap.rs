use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Keeping the `Some` values and unwrapping them is `flatten()`, without the `unwrap`.
    FilterSomeUnwrap, "filter-some-then-unwrap", Strict, Warning, ["style"],
    "`.filter(|x| x.is_some()).map(|x| x.unwrap())` is what `.flatten()` does"
}

impl FilterSomeUnwrap {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("map") {
                continue;
            }
            let Some(filter) = MethodCall::of(c.receiver) else { continue };
            if !filter.named("filter") {
                continue;
            }
            let (Some((p1, b1)), Some((p2, b2))) =
                (super::map_clone_closure::closure_of(filter), super::map_clone_closure::closure_of(c))
            else {
                continue;
            };
            let checks = MethodCall::of(b1).is_some_and(|m| {
                (m.named("is_some") || m.named("is_ok")) && simple_name(m.receiver) == Some(p1)
            });
            let unwraps =
                MethodCall::of(b2).is_some_and(|m| m.named("unwrap") && simple_name(m.receiver) == Some(p2));
            if checks && unwraps {
                cx.report(call, "`.flatten()` keeps and unwraps the values in one step").emit();
            }
        }
    }
}
