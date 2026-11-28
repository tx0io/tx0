use tx0_php::kind::{CONDITIONAL_EXPR, QUESTION};
use tx0_rule::Context;

rule! {
    /// `$name ?: 'guest'`: the short conditional falls back for every falsy value, `'0'`
    /// and `0` included, which is easy to overlook, and reads like `??`, which falls back
    /// for `null` only. Write the test out, or use `??` when `null` is meant.
    ShortTernary,
    "short-ternary",
    Strict,
    Note,
    ["style"],
    "the short conditional operator `?:` is used",
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("?:") && !cx.text().contains("? :") {
        return;
    }
    let found: Vec<_> = cx.nodes_of(CONDITIONAL_EXPR).filter(|e| e.children().count() == 2).collect();
    let mut symbols = crate::syntax::Symbols::default();
    for expr in found {
        let Some(span) = crate::syntax::token_span(expr, QUESTION) else { continue };
        cx.report_span(span, symbols.of(expr), "`?:` falls back for every falsy value").emit();
    }
}
