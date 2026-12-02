use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{operation, string_value, unparen, variable_name};

rule! {
    /// `if ($user->password == $request->input('password'))`: comparing the password a
    /// request sent with a stored one as text means the stored password is the password
    /// itself, readable by anyone who reads the database, and the comparison takes time
    /// that depends on the input. Store a hash made with `password_hash` (or Laravel's
    /// `Hash::make`) and check with `password_verify` (or `Hash::check`).
    ///
    /// Reported is a comparison with `==`, `===`, `!=` or `!==` of request input with a
    /// value named like a password: a variable, property or array key whose name contains
    /// `password`, `passwd` or is `pass`/`pwd`.
    PasswordComparedAsText,
    "password-compared-as-text",
    Strict,
    Warning,
    ["security", "cwe-256"],
    "a password from the request is compared as text with a stored one",
}

/// Whether `node` names a password: `$password`, `$user->password`, `$row['passwd']`.
fn names_password(node: SyntaxNode<'_>) -> bool {
    let node = unparen(node);
    let name = match node.kind() {
        VARIABLE => variable_name(node).map(str::to_owned),
        PROPERTY_FETCH => node
            .child_tokens()
            .filter(|t| t.kind() == IDENT)
            .last()
            .map(|t| String::from_utf8_lossy(t.text()).into_owned()),
        INDEX_EXPR => node.children().nth(1).and_then(string_value),
        _ => None,
    };
    name.is_some_and(|n| {
        let lower = n.to_ascii_lowercase();
        (lower.contains("password") || lower.contains("passwd") || lower == "pass" || lower == "pwd")
            && ![
                "confirm", "length", "len", "policy", "reset", "hash", "expire", "field", "rule", "min",
                "max",
            ]
            .iter()
            .any(|w| lower.contains(w))
    })
}

fn check(cx: &mut Context<'_>) {
    if !cx.text_has("ass") && !cx.text_has("pwd") {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if !matches!(op.op.kind(), EQ2 | EQ3 | NEQ | NEQ2) {
            continue;
        }
        let pairs = [(op.left, op.right), (op.right, op.left)];
        // The stored side must not itself be the request's value: comparing two fields of
        // the request, as a confirmation, stores nothing.
        let hit = pairs.iter().find(|(stored, sent)| {
            names_password(*stored)
                && crate::taint::input(cx, *stored).is_none()
                && crate::taint::input(cx, *sent).is_some()
        });
        if hit.is_some() {
            found.push((expr, op.op.text_range()));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range) in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            symbols.of(expr),
            "a password from the request is compared as text",
        )
        .note("store `password_hash(...)` and check with `password_verify` (Laravel: `Hash::check`)")
        .emit();
    }
}
