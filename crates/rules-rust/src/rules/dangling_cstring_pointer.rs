use tx0_rule::Context;
use tx0_rust::kind::{METHOD_CALL_EXPR, TRY_EXPR};
use tx0_syntax::SyntaxNode;

use crate::syntax::{Call, MethodCall};

declare! {
    /// `CString::new(s).unwrap().as_ptr()` returns a pointer into a `CString` that is dropped
    /// at the end of the statement, so the pointer dangles before anyone can use it. The
    /// `CString` has to live in a variable for as long as the pointer is used.
    DanglingCstringPointer, "dangling-cstring-pointer", Default, Error, ["bug", "security", "cwe-825"],
    "`as_ptr` is called on a temporary `CString`, whose memory is freed at once"
}

/// Whether an expression builds a `CString` that is not stored anywhere.
fn temporary_cstring(mut expr: SyntaxNode<'_>) -> bool {
    loop {
        if expr.kind() == TRY_EXPR {
            let Some(inner) = expr.first_child() else { return false };
            expr = inner;
            continue;
        }
        if let Some(call) = MethodCall::of(expr)
            && (call.named("unwrap") || call.named("expect"))
        {
            expr = call.receiver;
            continue;
        }
        return Call::of(expr).is_some_and(|c| {
            c.path_ends_with(&["CString", "new"]) || c.path_ends_with(&["CString", "from"])
        });
    }
}

impl DanglingCstringPointer {
    fn run(cx: &mut Context<'_>) {
        for call in cx.nodes_of(METHOD_CALL_EXPR) {
            let Some(c) = MethodCall::of(call) else { continue };
            if c.named("as_ptr") && temporary_cstring(c.receiver) {
                cx.report(
                    call,
                    "the `CString` is dropped at the end of the statement, so this pointer dangles",
                )
                .note("store the `CString` in a variable that outlives the pointer")
                .emit();
            }
        }
    }
}
