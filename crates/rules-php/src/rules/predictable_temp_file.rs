use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{calls, string_value, unparen};

rule! {
    /// `file_put_contents('/tmp/report.csv', $data)`: a fixed name in the shared temporary
    /// directory can be created first by another user, as a link to a file of the
    /// victim's, which the program then overwrites or reads. `tempnam` or `tmpfile`
    /// create a file with a name nobody can guess.
    PredictableTempFile,
    "predictable-temp-file",
    Recommended,
    Warning,
    ["security", "cwe-377"],
    "a file with a fixed name is created in the shared temporary directory",
}

/// The fixed start of a path: the literal itself, or the leftmost literal of a
/// concatenation.
fn start(node: SyntaxNode<'_>) -> Option<String> {
    let mut node = unparen(node);
    while node.kind() == BINARY_EXPR {
        node = node.first_child()?;
    }
    string_value(node)
}

fn check(cx: &mut Context<'_>) {
    if !cx.text().contains("/tmp/") {
        return;
    }
    let found: Vec<_> = calls(cx)
        .filter(|c| {
            matches!(c.name(), "file_put_contents" | "fopen" | "touch" | "mkdir" | "symlink" | "copy")
        })
        .filter_map(|c| {
            let path = if c.name() == "copy" || c.name() == "symlink" { c.arg(1) } else { c.arg(0) }?;
            start(path).filter(|s| s.starts_with("/tmp/") || s.starts_with("/var/tmp/")).map(|_| path)
        })
        .collect();
    for path in found {
        cx.report(path, "this name in the shared temporary directory can be guessed")
            .note("create the file with `tempnam` or `tmpfile`")
            .emit();
    }
}
