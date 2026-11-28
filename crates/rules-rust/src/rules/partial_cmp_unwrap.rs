use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `partial_cmp` returns `None` for NaN, so sorting floats with
    /// `sort_by(|a, b| a.partial_cmp(b).unwrap())` panics on the first NaN in the data.
    /// `f64::total_cmp` gives a total order without a panic.
    PartialCmpUnwrap, "partial-cmp-unwrap", Recommended, Warning, ["bug"],
    "`partial_cmp(..).unwrap()` panics when a float is NaN, where `total_cmp` orders every value"
}

impl PartialCmpUnwrap {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if !(c.named("unwrap") || c.named("expect")) {
                continue;
            }
            let Some(inner) = MethodCall::of(c.receiver) else { continue };
            if inner.named("partial_cmp") && !in_test(cx, call) {
                cx.report(call, "`partial_cmp(..).unwrap()` panics on NaN")
                    .note("use `total_cmp` for floats")
                    .emit();
            }
        }
    }
}
