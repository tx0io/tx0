//! A `+` or `-` in `calc()` without spaces around it, as `calc(100%-10px)`. CSS reads
//! `-10px` as a negative number, so there is no operator, and the declaration is dropped.

use tx0_css::kind::{DIMENSION, FUNCTION, NUMBER, PERCENTAGE};
use tx0_rule::Context;

use crate::syntax::function_name;

declare!(
    UnspacedCalcOperator,
    "unspaced-calc-operator",
    Default,
    ["bug"],
    "an operator in a math function has no spaces around it"
);

fn check(cx: &mut Context<'_>) {
    let functions: Vec<_> = cx
        .nodes_of(FUNCTION)
        .filter(|f| matches!(function_name(*f).as_str(), "calc" | "min" | "max" | "clamp"))
        .collect();
    let mut found = Vec::new();
    for function in functions {
        let tokens: Vec<_> = function.child_tokens().collect();
        for pair in tokens.windows(2) {
            let (before, token) = (pair[0], pair[1]);
            let numeric = |k| k == NUMBER || k == DIMENSION || k == PERCENTAGE;
            let signed = numeric(token.kind()) && matches!(token.text().first(), Some(b'+' | b'-'));
            if signed && numeric(before.kind()) {
                found.push((token, function));
            }
        }
    }
    for (token, function) in found {
        let range = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            crate::symbol(function),
            "the sign is read as part of the number; put spaces around the operator",
        )
        .emit();
    }
}
