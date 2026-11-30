use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::*;

declare! {
    /// A destructor runs during unwinding as well, and a second panic while a thread is
    /// already panicking aborts the process: the remaining destructors do not run and the
    /// first panic's message is all that is left. A `Mutex` the first panic poisoned makes
    /// `lock().unwrap()` in `drop` fail exactly then. A destructor that can fail should log
    /// or ignore the error, or check `std::thread::panicking()` first.
    ///
    /// Reported for `unwrap` and `expect` in the body of `Drop::drop`, unless the body asks
    /// `panicking()`, outside tests. Explicit `panic!` and assertions are taken as meant,
    /// and so is unwrapping what `take()` returns, which states that the value is there.
    PanicInDrop, "panic-in-drop", Strict, Warning, ["bug"],
    "a destructor unwraps a value, and a panic there aborts the process during unwinding"
}

impl PanicInDrop {
    fn run(cx: &mut Context<'_>) {
        if !cx.text_has("Drop") {
            return;
        }
        for imp in cx.nodes_of(IMPL) {
            let Some(body) = drop_body(imp) else { continue };
            let asks_panicking =
                body_nodes(body).any(|n| Call::of(n).is_some_and(|c| c.path_ends_with(&["panicking"])));
            if asks_panicking {
                continue;
            }
            let mut sites: Vec<(SyntaxNode<'_>, &str)> = body_nodes(body)
                .filter_map(|n| unwrap_site(n).map(|what| (n, what)))
                .filter(|(n, _)| !unwraps_take(*n) && !in_test(cx, *n))
                .collect();
            sites.sort_by_key(|(n, _)| n.text_range().start);
            for (node, what) in sites {
                cx.report(node, format!("{what} in `drop` aborts the process if it panics during unwinding"))
                    .note("handle the error in the destructor, or check `std::thread::panicking()` first")
                    .emit();
            }
        }
    }
}

/// The body of `fn drop` in an `impl Drop for T`.
fn drop_body(imp: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut types = imp.children().filter(|c| is_type(c.kind()));
    let trait_type = types.next()?;
    types.next()?;
    imp.child_token(FOR_KW)?;
    let path = path_text(trait_type);
    if path != "Drop" && !ends_with(&path, &["ops", "Drop"]) {
        return None;
    }
    imp.child(ASSOC_ITEM_LIST)?
        .children()
        .find(|f| f.kind() == FN && item_name(*f) == Some("drop"))?
        .child(BLOCK)
}

/// Whether an `unwrap` or `expect` is called on the result of `take()`.
fn unwraps_take(call: SyntaxNode<'_>) -> bool {
    MethodCall::of(call)
        .and_then(|c| MethodCall::of(unparen(c.receiver)))
        .is_some_and(|inner| inner.named("take") && inner.arg_count() == 0)
}
