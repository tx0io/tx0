use tx0_rule::Context;
use tx0_rust::kind::{
    AWAIT_EXPR, BLOCK, BLOCK_EXPR, CALL_EXPR, CLOSURE_EXPR, FN, IDENT_PAT, LET_STMT, NAME, TRY_EXPR,
};
use tx0_syntax::SyntaxNode;

use crate::scope::Scopes;
use crate::syntax::{Call, MethodCall, in_async, simple_name, text};

declare! {
    /// A guard of a `std::sync::Mutex`, an `RwLock` or a `RefCell` that is still alive at
    /// an `.await` is held while the task is suspended. Other tasks on the same thread that
    /// want the lock then block the executor or deadlock, and a `RefCell` borrow can make
    /// them panic. Dropping the guard before the `.await`, or an async-aware lock, avoids it.
    ///
    /// Reported for a guard bound with `let` in an async body, when an `.await` follows in
    /// the same block before the guard is passed to `drop`. Locks whose acquisition is
    /// itself awaited, as Tokio's, are not reported.
    LockHeldAcrossAwait, "lock-held-across-await", Recommended, Warning, ["bug", "concurrency"],
    "a lock guard or `RefCell` borrow is held across an `.await`"
}

/// The name of the acquiring method, for a value like `m.lock().unwrap()`.
fn acquires(mut expr: SyntaxNode<'_>) -> Option<&str> {
    loop {
        if expr.kind() == TRY_EXPR {
            expr = expr.first_child()?;
            continue;
        }
        let call = MethodCall::of(expr)?;
        let name = text(call.name);
        match name {
            "lock" | "write" | "read" | "borrow_mut" | "borrow" if call.arg_count() == 0 => {
                return Some(name);
            }
            "unwrap" | "expect" => expr = call.receiver,
            _ => return None,
        }
    }
}

impl LockHeldAcrossAwait {
    fn run(cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for statement in cx.nodes_of(LET_STMT) {
            let Some(pattern) = statement.first_child().filter(|p| p.kind() == IDENT_PAT) else { continue };
            let Some(name) = pattern.child(NAME) else { continue };
            let Some(value) = statement.children().last() else { continue };
            let Some(method) = acquires(value) else { continue };
            let lock = matches!(method, "lock" | "write" | "read");
            if lock && !crate::syntax::file_names_locks(cx.text()) || !lock && !cx.text().contains("RefCell")
            {
                continue;
            }
            if !in_async(statement) {
                continue;
            }
            let Some(block) = statement.parent().filter(|b| b.kind() == BLOCK) else { continue };
            let Some(binding) = scopes.declared(name) else { continue };
            let start = statement.text_range().end;
            // Where the guard is dropped explicitly, if it is.
            let dropped = scopes
                .uses(binding)
                .iter()
                .map(|&id| cx.tree().node(id))
                .filter(|u| {
                    u.parent()
                        .and_then(tx0_syntax::SyntaxNode::parent)
                        .filter(|c| c.kind() == CALL_EXPR)
                        .and_then(Call::of)
                        .is_some_and(|c| c.path_ends_with(&["drop"]))
                })
                .map(|u| u.text_range().start)
                .min()
                .unwrap_or(u32::MAX);
            let await_after = block.descendants().find(|d| {
                d.kind() == AWAIT_EXPR
                    && d.text_range().start > start
                    && d.text_range().start < dropped
                    && !d.ancestors().take_while(|a| *a != block).any(|a| {
                        matches!(a.kind(), CLOSURE_EXPR | FN)
                            || (a.kind() == BLOCK_EXPR && a.child_token(tx0_rust::kind::ASYNC_KW).is_some())
                    })
            });
            let Some(await_expr) = await_after else { continue };
            let guard = String::from_utf8_lossy(name.text()).into_owned();
            let what = if method.starts_with("borrow") { "borrow" } else { "lock guard" };
            cx.report(statement, format!("the {what} `{guard}` is still held at a later `.await`"))
                .label(await_expr, "the task may be suspended here")
                .note("drop the guard before awaiting, or use an async-aware lock")
                .emit();
            let _ = simple_name;
        }
    }
}
