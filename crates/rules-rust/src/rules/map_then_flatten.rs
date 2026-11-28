use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// Chaining `map` and `flatten` names two steps for one idea; `flat_map` for iterators and
    /// `filter_map` for options say it at once.
    MapThenFlatten, "map-then-flatten", Strict, Warning, ["style"],
    "`.map(f).flatten()` is what `.flat_map(f)` or `.filter_map(f)` does in one step"
}

impl MapThenFlatten {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !c.named("flatten") || c.arg_count() != 0 {
                continue;
            }
            let Some(inner) = MethodCall::of(c.receiver) else { continue };
            if inner.named("map") && inner.arg_count() == 1 {
                cx.report(call, "`.map(..).flatten()` is `.flat_map(..)`").emit();
            }
        }
    }
}
