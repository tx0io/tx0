use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{operation, unparen};

rule! {
    /// `if ('admin' === $role)`: the literal first guards against typing `=` for `==`,
    /// which other rules report anyway, and reads backwards. For teams that write the
    /// variable first; teams that follow the `WordPress` standard, which asks for this
    /// order, leave the rule off.
    YodaCondition,
    "yoda-condition",
    Strict,
    Note,
    ["style"],
    "a comparison puts the literal before the variable",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if !matches!(op.op.kind(), EQ2 | EQ3 | NEQ | NEQ2) {
            continue;
        }
        let literal = |n| matches!(unparen(n).kind(), LITERAL);
        let variable =
            |n| matches!(unparen(n).kind(), VARIABLE | PROPERTY_FETCH | INDEX_EXPR | STATIC_PROPERTY);
        if literal(op.left) && variable(op.right) {
            found.push((expr, op.op.text_range()));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range) in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            symbols.of(expr),
            "the literal comes before the variable",
        )
        .emit();
    }
}
