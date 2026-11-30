use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// A panic cannot unwind out of a function with the `"C"` ABI or another foreign ABI
    /// that does not allow it: the caller in C has no way to clean up, so Rust aborts the
    /// whole process at the boundary (older compilers left the behavior undefined). A function
    /// called from foreign code should turn failures into return codes, or catch panics with
    /// `std::panic::catch_unwind`. The `"C-unwind"` ABI states that unwinding is wanted.
    ///
    /// Reported for `unwrap` and `expect` in the body of an `extern` function, outside a
    /// closure given to `catch_unwind` and outside tests. Explicit `panic!` and assertions
    /// are taken as meant to stop the process, and so are unwrapping a lock, which fails only
    /// after another panic, and unwrapping an entry of a foreign function table, as
    /// `(**env).NewGlobalRef.unwrap()`.
    PanicAcrossFfi, "panic-across-ffi", Strict, Warning, ["bug", "unsafe"],
    "a function with a foreign ABI unwraps a value, and a panic there aborts the process"
}

impl PanicAcrossFfi {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("extern") {
            return;
        }
        for function in cx.nodes_of(FN) {
            let Some(abi) = function.child(ABI) else { continue };
            if !aborts_on_unwind(abi) {
                continue;
            }
            let Some(body) = function.child(BLOCK) else { continue };
            let name = item_name(function).unwrap_or("").to_string();
            let mut sites: Vec<(SyntaxNode<'_>, &str)> = body_nodes(body)
                .filter_map(|n| unwrap_site(n).map(|what| (n, what)))
                .filter(|(n, _)| !caught(*n, body) && !in_test(cx, *n) && !conventional(*n))
                .collect();
            sites.sort_by_key(|(n, _)| n.text_range().start);
            for (node, what) in sites {
                cx.report(node, format!("{what} in `extern fn {name}` aborts the process if it panics"))
                    .note("return an error code, or catch the panic with `std::panic::catch_unwind`")
                    .emit();
            }
        }
    }
}

/// Whether an ABI does not let panics unwind through it: `extern`, `extern "C"`,
/// `extern "system"` and the other foreign ABIs, but not `"Rust"` or the `-unwind` ones.
fn aborts_on_unwind(abi: SyntaxNode<'_>) -> bool {
    let Some(name) = abi.child_token(STRING).and_then(string_value) else { return true };
    !(name == "Rust" || name == "rust-call" || name.ends_with("-unwind"))
}

/// Whether a node is inside a call of `catch_unwind` within the body.
fn caught(node: SyntaxNode<'_>, body: SyntaxNode<'_>) -> bool {
    node.ancestors()
        .take_while(|a| *a != body)
        .any(|a| Call::of(a).is_some_and(|c| c.path_ends_with(&["catch_unwind"])))
}

/// Whether an `unwrap` or `expect` is one that code unwraps by convention: the result of
/// `lock`, `read` or `write` without arguments, or a field of a dereferenced pointer, as the
/// function tables of JNI.
fn conventional(call: SyntaxNode<'_>) -> bool {
    let Some(receiver) = MethodCall::of(call).map(|c| unparen(c.receiver)) else { return false };
    if MethodCall::of(receiver)
        .is_some_and(|m| matches!(text(m.name), "lock" | "read" | "write") && m.arg_count() == 0)
    {
        return true;
    }
    receiver.kind() == FIELD_EXPR
        && receiver
            .first_child()
            .map(unparen)
            .is_some_and(|base| base.kind() == PREFIX_EXPR && base.child_token(STAR).is_some())
}
