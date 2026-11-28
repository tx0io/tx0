use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{operation, unparen};

rule! {
    /// `$total == 0.3`: most decimal fractions have no exact binary form, so a computed
    /// float rarely equals the literal even when the numbers look the same. Compare the
    /// difference with a small tolerance, or compute in integers such as cents.
    FloatEquality,
    "float-equality",
    Strict,
    Warning,
    ["bug"],
    "a value is compared for equality with a floating-point literal",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if !matches!(op.op.kind(), EQ2 | EQ3 | NEQ | NEQ2) {
            continue;
        }
        let float = |n| {
            let n = unparen(n);
            n.kind() == LITERAL && n.first_token().is_some_and(|t| t.kind() == FLOAT)
        };
        // A comparison of two literals is a constant, which other rules report.
        if float(op.left) != float(op.right) {
            found.push((expr, op.op.text_range()));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range) in found {
        let span = tx0_diagnostics::Span::new(range.start, range.end);
        cx.report_span(span, symbols.of(expr), "a float is compared for exact equality")
            .note("compare with a tolerance, as `abs($a - $b) < 1e-9`")
            .emit();
    }
}
