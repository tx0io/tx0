use tx0_php::kind::*;
use tx0_rule::Context;

use crate::syntax::string_value;

rule! {
    /// `'Hello ' . 'world'`: two string literals concatenated on one line are one string
    /// written in two pieces. Joining them reads better. Literals split over lines, which
    /// keep long text readable, are left alone.
    LiteralConcatenation,
    "literal-concatenation",
    All,
    Note,
    ["style"],
    "two string literals are concatenated on one line",
}

fn check(cx: &mut Context<'_>) {
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = expr.child_tokens().next().filter(|t| t.kind() == DOT) else { continue };
        let mut children = expr.children();
        let (Some(left), Some(right)) = (children.next(), children.next()) else { continue };
        // The rightmost operand of a chain on the left.
        let mut last = left;
        while last.kind() == BINARY_EXPR && last.child_tokens().next().is_some_and(|t| t.kind() == DOT) {
            match last.children().nth(1) {
                Some(r) => last = r,
                None => break,
            }
        }
        if string_value(last).is_none() || string_value(right).is_none() {
            continue;
        }
        let Some(between) = cx.text().get(last.text_range().end as usize..right.text_range().start as usize)
        else {
            continue;
        };
        if !between.contains('\n') && !between.contains("//") && !between.contains("/*") {
            found.push((expr, op.text_range()));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range) in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            symbols.of(expr),
            "two string literals are joined with `.`",
        )
        .note("write them as one string")
        .emit();
    }
}
