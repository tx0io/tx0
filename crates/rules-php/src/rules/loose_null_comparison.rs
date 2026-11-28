use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::{literal_keyword, operation};

rule! {
    /// `$x == null`: the loose comparison is also true for `false`, `0`, `''`, `'0'` and
    /// an empty array, which is rarely what a test for a missing value means. `=== null`
    /// or `is_null` tests for `null` alone.
    LooseNullComparison,
    "loose-null-comparison",
    Strict,
    Warning,
    ["bug"],
    "a value is compared with `null` by `==` or `!=`",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if matches!(op.op.kind(), EQ2 | NEQ)
            && (literal_keyword(op.left) == Some(NULL_KW) || literal_keyword(op.right) == Some(NULL_KW))
        {
            found.push((expr, op.op.text_range()));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range) in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            symbols.of(expr),
            "a loose comparison with `null` also matches `false`, `0` and `''`",
        )
        .note("use `=== null` or `!== null`")
        .emit();
    }
}
