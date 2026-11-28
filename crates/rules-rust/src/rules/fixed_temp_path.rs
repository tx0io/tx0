use tx0_rule::Context;
use tx0_rust::kind::{ARG_LIST, LITERAL};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall, ends_with, in_test, string_literal, text};

declare! {
    /// A fixed path like `/tmp/app.log` in the shared temporary directory can be created in
    /// advance by another user, as a link to a file of the victim's or as a file the
    /// attacker can read (CWE-377). `tempfile` or `std::env::temp_dir` with a random name
    /// and exclusive creation avoids it.
    FixedTempPath, "fixed-temp-path", Recommended, Warning, ["security", "cwe-377"],
    "a fixed path in the shared temporary directory is used"
}

/// Functions and methods that take a path to open, create or change a file system entry.
const PATH_FUNCTIONS: [&str; 14] = [
    "create",
    "open",
    "write",
    "create_dir",
    "create_dir_all",
    "create_new",
    "read_to_string",
    "copy",
    "rename",
    "remove_file",
    "set_permissions",
    "symlink",
    "append",
    "read",
];

/// Whether a call takes a path to a file system entry: one of [`PATH_FUNCTIONS`], or a
/// constructor of `Path` or `PathBuf`.
fn opens_path(call: SyntaxNode<'_>) -> bool {
    if let Some(c) = Call::of(call) {
        let Some(path) = c.path() else { return false };
        let last = path.rsplit("::").next().unwrap_or("");
        return PATH_FUNCTIONS.contains(&last)
            || ends_with(&path, &["Path", "new"])
            || ends_with(&path, &["PathBuf", "from"]);
    }
    MethodCall::of(call).is_some_and(|m| PATH_FUNCTIONS.contains(&text(m.name)))
}

impl FixedTempPath {
    fn run(cx: &mut Context<'_>) {
        for literal in cx.nodes_of(LITERAL) {
            let Some(value) = string_literal(literal) else { continue };
            if !(value.starts_with("/tmp/") || value.starts_with("/var/tmp/")) || value.len() < 6 {
                continue;
            }
            let call =
                literal.parent().filter(|p| p.kind() == ARG_LIST).and_then(tx0_syntax::SyntaxNode::parent);
            if !call.is_some_and(opens_path) || in_test(cx, literal) {
                continue;
            }
            cx.report(literal, format!("`{value}` is a fixed name in the shared temporary directory"))
                .note("create temporary files with a random name, as the `tempfile` crate does")
                .emit();
        }
    }
}
