//! `calc()` around a single value, as `calc(10px)`. It computes nothing.

use tx0_css::kind::FUNCTION;
use tx0_rule::Context;

use crate::syntax::function_name;

declare!(CalcSingleValue, "calc-single-value", Strict, ["style"], "calc() wraps a single value");

fn check(cx: &mut Context<'_>) {
    let found: Vec<_> = cx
        .nodes_of(FUNCTION)
        .filter(|f| {
            function_name(*f) == "calc" && f.children().next().is_none() && f.child_tokens().count() == 4
        })
        .collect();
    for function in found {
        cx.report(function, "`calc()` around a single value computes nothing").emit();
    }
}
