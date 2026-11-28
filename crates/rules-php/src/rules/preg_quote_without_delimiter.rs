use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, calls, string_value};

rule! {
    /// `'/' . preg_quote($word) . '/'`: without its second argument `preg_quote` does not
    /// escape `/`, so a `/` in the value ends the pattern early, and the rest is read as
    /// modifiers or fails. Pass the delimiter: `preg_quote($word, '/')`.
    PregQuoteWithoutDelimiter,
    "preg-quote-without-delimiter",
    Recommended,
    Warning,
    ["bug"],
    "`preg_quote` without a delimiter is put into a pattern delimited by `/`",
}

/// The leftmost operand of the concatenation `node` is in, at the top of the chain.
fn pattern_start(call: SyntaxNode<'_>) -> Option<String> {
    let mut top = call;
    while let Some(parent) = top.parent() {
        if parent.kind() == BINARY_EXPR && parent.child_tokens().next().is_some_and(|t| t.kind() == DOT) {
            top = parent;
        } else {
            break;
        }
    }
    if top == call {
        return None;
    }
    let mut first = top;
    while first.kind() == BINARY_EXPR {
        first = first.first_child()?;
    }
    string_value(first)
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("preg_quote") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| c.name() == "preg_quote" && c.arg_count() == 1)
        .filter(|c| pattern_start(c.node).is_some_and(|s| s.starts_with('/')))
        .map(|c: Call<'_>| c.node)
        .collect();
    for node in found {
        cx.report(node, "`preg_quote` does not escape `/` without a delimiter argument")
            .note("pass the delimiter: `preg_quote($value, '/')`")
            .emit();
    }
}
