use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, operation, unparen};

rule! {
    /// `md5($a) == $stored`: hex digests such as `0e462097431906509019562988736854` look
    /// like numbers in scientific notation to `==`, which compares them as numbers, so
    /// two different hashes that both start with `0e` and continue with digits are
    /// equal. A password or token check written this way accepts the wrong input.
    /// `hash_equals` compares exactly and in constant time.
    LooseHashComparison,
    "loose-hash-comparison",
    Default,
    Error,
    ["bug", "security", "cwe-697"],
    "a hash is compared with `==` or `!=`",
}

const HASHES: [&str; 8] = ["md5", "sha1", "hash", "hash_hmac", "md5_file", "sha1_file", "crypt", "hash_file"];

fn hash(node: SyntaxNode<'_>) -> bool {
    Call::of(unparen(node))
        .is_some_and(|c| HASHES.contains(&c.name()) && c.arg(2).is_none_or(|_| c.name() != "hash"))
}

fn check(cx: &mut Context<'_>) {
    if !HASHES.iter().any(|h| cx.text().contains(h)) {
        return;
    }
    let mut found = Vec::new();
    for expr in cx.nodes_of(BINARY_EXPR) {
        let Some(op) = operation(expr) else { continue };
        if matches!(op.op.kind(), EQ2 | NEQ) && (hash(op.left) || hash(op.right)) {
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
