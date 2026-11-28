use tx0_php::kind::*;
use tx0_rule::Context;

rule! {
    /// `'Total: ' . $a + $b`: PHP 8 gives `+` and `-` precedence over `.`, so this adds
    /// first and concatenates after; PHP 7 concatenated first and then added a number to
    /// a string. Code that mixes the operators without parentheses means one thing or the
    /// other depending on the version, and readers cannot tell which was meant.
    ConcatenationWithArithmetic,
    "concatenation-with-arithmetic",
    Recommended,
    Warning,
    ["bug"],
    "`.` and `+` or `-` are mixed without parentheses",
}

fn op(node: tx0_syntax::SyntaxNode<'_>) -> Option<tx0_syntax::SyntaxKind> {
    (node.kind() == BINARY_EXPR)
        .then(|| node.child_tokens().next().map(tx0_syntax::SyntaxToken::kind))
        .flatten()
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains(" . ") && !cx.text().contains("'.") && !cx.text().contains(".$") {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(outer) = op(expr) else { continue };
        let arithmetic = |k| matches!(k, PLUS | MINUS);
        let inner_mixed = expr
            .children()
            .filter_map(op)
            .any(|inner| outer == DOT && arithmetic(inner) || arithmetic(outer) && inner == DOT);
        if inner_mixed {
            found.push(expr);
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for expr in found {
        let Some(token) = expr.child_tokens().next() else { continue };
        let r = token.text_range();
        cx.report_span(
            tx0_diagnostics::Span::new(r.start, r.end),
            symbols.of(expr),
            "this mixes `.` with `+` or `-` without parentheses",
        )
        .note("PHP 8 adds before it concatenates; add parentheses to say which is meant")
        .emit();
    }
}
