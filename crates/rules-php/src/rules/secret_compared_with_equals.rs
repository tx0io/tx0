use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{literal_keyword, operation, string_value, unparen, variable_name};

rule! {
    /// `if ($token === $_POST['token'])`: `==` and `===` stop at the first differing
    /// byte, so the time a comparison takes tells an attacker how much of a guessed token,
    /// signature or HMAC was right, and lets them guess it byte by byte. `hash_equals`
    /// takes the same time whatever the input.
    SecretComparedWithEquals,
    "secret-compared-with-equals",
    Recommended,
    Warning,
    ["security", "cwe-208"],
    "a token, signature or hash is compared with `==` or `===`",
}

/// The name a value is known by: a variable, a property or a string key.
fn name(node: SyntaxNode<'_>) -> Option<String> {
    let node = unparen(node);
    match node.kind() {
        VARIABLE => variable_name(node).map(str::to_owned),
        PROPERTY_FETCH => node
            .child_tokens()
            .filter(|t| t.kind() == IDENT)
            .last()
            .map(|t| String::from_utf8_lossy(t.text()).into_owned()),
        INDEX_EXPR => node.children().nth(1).and_then(string_value),
        _ => None,
    }
}

fn secret(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    ["token", "signature", "hmac", "digest", "nonce", "secret", "api_key", "apikey"]
        .iter()
        .any(|w| lower.contains(w))
        && !["type", "name", "count", "length", "len", "expires", "id_token_hint", "_url", "key_name"]
            .iter()
            .any(|w| lower.ends_with(w))
}

fn constant(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    matches!(node.kind(), LITERAL | NAME_EXPR | CLASS_CONST | ARRAY_EXPR) || literal_keyword(node).is_some()
}

fn check(cx: &mut Context<'_>) {
    let text = cx.text();
    if !["token", "ignature", "hmac", "digest", "nonce", "secret"].iter().any(|w| text.contains(w)) {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if !matches!(op.op.kind(), EQ2 | EQ3 | NEQ | NEQ2) || constant(op.left) || constant(op.right) {
            continue;
        }
        let named = name(op.left).filter(|n| secret(n)).or_else(|| name(op.right).filter(|n| secret(n)));
        if let Some(n) = named {
            found.push((expr, op.op.text_range(), n));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range, n) in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            symbols.of(expr),
            format!("`{n}` is compared in time that depends on the input"),
        )
        .note("compare secrets with `hash_equals`")
        .emit();
    }
}
