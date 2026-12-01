use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, only_assignment, operation, unparen, variable_name};

rule! {
    /// `md5($a) == $stored`: hex digests such as `0e462097431906509019562988736854` look
    /// like numbers in scientific notation to `==`, which compares them as numbers, so
    /// two different hashes that both start with `0e` and continue with digits are
    /// equal. A password or token check written this way accepts the wrong input.
    /// `hash_equals` compares exactly and in constant time. A variable whose only
    /// assignment before the comparison, in the same function, is a hash counts as one.
    LooseHashComparison,
    "loose-hash-comparison",
    Default,
    Error,
    ["bug", "security", "cwe-697"],
    "a hash is compared with `==` or `!=`",
}

const HASHES: [&str; 8] = ["md5", "sha1", "hash", "hash_hmac", "md5_file", "sha1_file", "crypt", "hash_file"];

/// Whether `node` is a call of a hash function, or a variable whose only assignment before,
/// in the same function, is one: `$expected = md5($payload); if ($expected == $sig)`.
fn hash(node: SyntaxNode<'_>, hashed: &[&str]) -> bool {
    let node = unparen(node);
    let node = match variable_name(node) {
        Some(name) if hashed.contains(&name) => only_assignment(node).unwrap_or(node),
        _ => node,
    };
    is_hash_call(node)
}

fn is_hash_call(node: SyntaxNode<'_>) -> bool {
    Call::of(unparen(node))
        .is_some_and(|c| HASHES.contains(&c.name()) && c.arg(2).is_none_or(|_| c.name() != "hash"))
}

fn check(cx: &mut Context<'_>) {
    if !HASHES.iter().any(|h| cx.text().contains(h)) {
        return;
    }
    // The variables some assignment of the file gives a hash, so that only their uses are
    // followed back.
    let hashed: Vec<&str> = cx
        .nodes_of(ASSIGN_EXPR)
        .filter(|a| a.children().nth(1).is_some_and(is_hash_call))
        .filter_map(|a| a.first_child().and_then(variable_name))
        .collect();
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if matches!(op.op.kind(), EQ2 | NEQ) && (hash(op.left, &hashed) || hash(op.right, &hashed)) {
            found.push((expr, op.op.text_range()));
        }
    }
    let mut symbols = crate::syntax::Symbols::default();
    for (expr, range) in found {
        cx.report_span(
            tx0_diagnostics::Span::new(range.start, range.end),
            symbols.of(expr),
            "a hash is compared loosely",
        )
        .note("hex digests starting with `0e` compare as numbers; use `hash_equals`")
        .emit();
    }
}
