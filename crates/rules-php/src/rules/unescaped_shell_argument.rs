use tx0_php::kind::*;
use tx0_rule::Context;
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, calls, unparen};

rule! {
    /// `exec('convert ' . $file . ' out.png')`: a value put into a shell command without
    /// `escapeshellarg` is split at spaces and can bring `;`, `|` or `$( )` of its own,
    /// wherever it comes from. Values that are escaped, cast to numbers, or constants are
    /// left alone.
    UnescapedShellArgument,
    "unescaped-shell-argument",
    Recommended,
    Warning,
    ["security", "cwe-78"],
    "a value is put into a shell command without escaping",
}

/// The first part of a command that is a variable value without escaping.
fn unescaped(node: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let node = unparen(node);
    match node.kind() {
        VARIABLE | PROPERTY_FETCH | INDEX_EXPR | STATIC_PROPERTY => Some(node),
        BINARY_EXPR if node.child_tokens().next().is_some_and(|t| t.kind() == DOT) => {
            node.children().find_map(unescaped)
        }
        INTERPOLATED_STRING => node.children().find_map(|p| {
            if p.kind() == INTERPOLATION { p.first_child().and_then(unescaped) } else { unescaped(p) }
        }),
        CALL_EXPR => {
            let call = Call::of(node)?;
            matches!(call.name(), "implode" | "join" | "sprintf" | "trim")
                .then(|| call.args().find_map(unescaped))
                .flatten()
        }
        _ => None,
    }
}

fn check(cx: &mut Context<'_>) {
    if !["exec", "system", "passthru", "shell_exec", "popen"].iter().any(|s| cx.text().contains(s)) {
        return;
    }
    let mut found = Vec::new();
    for call in calls(cx) {
        if !matches!(call.name(), "exec" | "system" | "passthru" | "shell_exec" | "popen" | "proc_open") {
            continue;
        }
        let Some(command) = call.arg(0) else { continue };
        // A whole command in a variable is the caller's business; parts of one built here are this code's.
        if matches!(unparen(command).kind(), VARIABLE | PROPERTY_FETCH | INDEX_EXPR | ARRAY_EXPR) {
            continue;
        }
        if let Some(part) = unescaped(command) {
            found.push((part, call.node));
        }
    }
    for (part, call) in found {
        cx.report(part, "this value goes into the shell command unescaped")
            .label(call, "the command runs here")
            .note("wrap it in `escapeshellarg`")
            .emit();
    }
}
