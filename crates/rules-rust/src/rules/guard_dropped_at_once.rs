use tx0_rule::Context;
use tx0_rust::kind::{FIELD_EXPR, LET_STMT, METHOD_CALL_EXPR, PATH_EXPR, TRY_EXPR, WILDCARD_PAT};
use tx0_syntax::SyntaxNode;

use crate::syntax::MethodCall;
use crate::syntax::one_line_cut;

declare! {
    /// `let _ = mutex.lock();` locks and unlocks at once: `_` is not a binding, so the guard
    /// is dropped at the end of the statement and nothing after it is protected. A named
    /// binding, as `let _guard`, keeps the lock until the end of the scope.
    GuardDroppedAtOnce, "guard-dropped-at-once", Default, Warning, ["bug", "concurrency"],
    "the guard of a lock is bound to `_` and released at once"
}

/// The lock call in an expression like `m.lock()`, `m.lock().unwrap()` or `rw.write()?`.
fn lock_call(mut expr: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    loop {
        if expr.kind() == TRY_EXPR {
            expr = expr.first_child()?;
            continue;
        }
        let call = MethodCall::of(expr)?;
        // `read` and `write` are also the names of methods that return data, as in shell and
        // file APIs; they count only on a named lock.
        let named_lock = matches!(call.receiver.kind(), PATH_EXPR | FIELD_EXPR);
        let acquires = call.named("lock")
            || call.named("blocking_lock")
            || (named_lock && (call.named("write") || call.named("read")));
        if acquires && call.arg_count() == 0 {
            return Some(expr);
        }
        if (call.named("unwrap") || call.named("expect")) && call.arg_count() <= 1 {
            expr = call.receiver;
            continue;
        }
        return None;
    }
}

impl GuardDroppedAtOnce {
    fn run(cx: &mut Context<'_>) {
        for statement in cx.nodes_of(LET_STMT) {
            let mut children = statement.children();
            let Some(pattern) = children.next() else { continue };
            if pattern.kind() != WILDCARD_PAT {
                continue;
            }
            let Some(value) = children.last() else { continue };
            if value.kind() != METHOD_CALL_EXPR && value.kind() != TRY_EXPR {
                continue;
            }
            if let Some(call) = lock_call(value) {
                let text = one_line_cut(cx, call);
                cx.report(statement, format!("the guard of `{text}` is released at once"))
                    .note("bind it to a name, as `let _guard = ...`, to hold the lock")
                    .emit();
            }
        }
    }
}
