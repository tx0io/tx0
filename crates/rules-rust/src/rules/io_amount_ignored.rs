use tx0_rule::Context;
use tx0_rust::kind::*;

use crate::syntax::*;

declare! {
    /// `read` and `write` may move fewer bytes than asked for and return how many they moved.
    /// `file.write(&buf)?;` drops that count, so the rest of `buf` is silently lost; `write_all`
    /// and `read_exact` loop until everything is done. Reported when the argument is a byte
    /// buffer, since many types have a `write` method of their own.
    IoAmountIgnored, "partial-read-write-ignored", Recommended, Warning, ["bug"],
    "the count returned by `read` or `write` is dropped, so a partial read or write goes unnoticed"
}

impl IoAmountIgnored {
    fn run(cx: &mut Context<'_>) {
        for statement in cx.nodes_of(EXPR_STMT) {
            let Some(mut expr) = statement.first_child() else { continue };
            // `x.write(b)?`, `x.write(b).unwrap()` and `x.write(b).expect(..)` as statements.
            if expr.kind() == TRY_EXPR {
                let Some(inner) = expr.first_child() else { continue };
                expr = inner;
            } else if let Some(call) = MethodCall::of(expr) {
                if !(call.named("unwrap") || call.named("expect")) {
                    continue;
                }
                expr = call.receiver;
            } else {
                continue;
            }
            if expr.kind() == AWAIT_EXPR {
                let Some(inner) = expr.first_child() else { continue };
                expr = inner;
            }
            let Some(call) = MethodCall::of(expr) else { continue };
            let name = text(call.name);
            if !matches!(name, "read" | "write" | "read_vectored" | "write_vectored") || call.arg_count() != 1
            {
                continue;
            }
            // Many types have a `write` of their own; a byte buffer as argument and a receiver
            // other than `self` point to `std::io`.
            let Some(arg) = call.arguments().next() else { continue };
            let arg_text = cx.text_of(arg);
            let bytes = arg_text.starts_with("b\"")
                || arg_text.contains("as_bytes()")
                || arg_text.starts_with("&mut ")
                || arg_text.starts_with('&') && arg_text.contains('[')
                || ["buf", "&buf", "buffer", "&buffer", "bytes", "&bytes", "data", "&data"]
                    .contains(&arg_text);
            if !bytes || simple_name(call.receiver) == Some("self") {
                continue;
            }
            let whole = if name.starts_with("read") { "read_exact" } else { "write_all" };
            cx.report(expr, format!("the number of bytes `{name}` handled is dropped"))
                .note(format!("use `{whole}`, or loop on the returned count"))
                .emit();
        }
    }
}
