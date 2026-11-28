use tx0_rule::Context;
use tx0_rust::kind::{CALL_EXPR, METHOD_CALL_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall, int_value, text};

declare! {
    /// Mode bits like `0o777` or `0o666` let every user on the machine write the file, and
    /// change or replace what the program later reads (CWE-732). Files are normally writable
    /// by their owner only, as `0o644` or `0o600`.
    WorldWritablePermissions, "world-writable-permissions", Recommended, Warning, ["security", "cwe-732"],
    "a file mode lets every user write"
}

fn report(cx: &mut Context<'_>, call: SyntaxNode<'_>, arg: Option<SyntaxNode<'_>>) {
    let Some(mode) = arg.and_then(int_value) else { return };
    if mode & 0o002 != 0 && mode <= 0o7777 {
        cx.report(call, format!("mode `0o{mode:o}` lets every user write")).emit();
    }
}

impl WorldWritablePermissions {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if matches!(text(c.name), "mode" | "set_mode" | "chmod") && c.arg_count() == 1 {
                report(cx, call, c.arguments().next());
            }
        }
        for call in cx.nodes_of(CALL_EXPR) {
            let Some(c) = Call::of(call) else { continue };
            if c.path_ends_with(&["Permissions", "from_mode"]) || c.path_ends_with(&["chmod"]) {
                report(cx, call, c.arguments().last());
            }
        }
    }
}
