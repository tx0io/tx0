use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{operation, plain_name};

rule! {
    /// `$x == NAN` or `$x === NAN`: NaN is not equal to anything, itself included, so the
    /// comparison is always false and its negation always true. `is_nan($x)` tests for
    /// it.
    NanComparison,
    "nan-comparison",
    Default,
    Error,
    ["bug"],
    "a value is compared with `NAN`, which equals nothing",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("NAN") {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if !matches!(op.op.kind(), EQ2 | EQ3 | NEQ | NEQ2) {
            continue;
        }
        let nan = |n| plain_name(n).is_some_and(|n| n == "nan");
        if nan(op.left) || nan(op.right) {
            let always = if matches!(op.op.kind(), EQ2 | EQ3) { "false" } else { "true" };
            found.push((expr, op.op.text_range(), always));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range, always) in found {
        let span = tx0_diagnostics::Span::new(range.start, range.end);
        cx.report_span(span, symbols.of(expr), format!("a comparison with `NAN` is always {always}"))
            .note("use `is_nan()`")
            .emit();
    }
}
