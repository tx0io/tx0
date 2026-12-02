use tx0_rule::Context;
use tx0_rust::kind::*;
use tx0_syntax::SyntaxNode;

use crate::syntax::one_line_cut;
use crate::syntax::*;

declare! {
    /// Temporaries live until the end of the statement, so in
    /// `m.lock().unwrap().push(m.lock().unwrap().len())` the first guard still holds the mutex
    /// when the second `lock()` waits for it. `std::sync::Mutex` is not reentrant; the thread
    /// waits forever.
    DoubleLock, "same-lock-taken-twice", Default, Error, ["bug", "concurrency"],
    "a statement locks the same mutex twice, which deadlocks because the first guard is still alive"
}

/// `node` is `outer` or lies inside it.
fn within(node: SyntaxNode<'_>, outer: SyntaxNode<'_>) -> bool {
    node.id() == outer.id() || node.ancestors().any(|a| a.id() == outer.id())
}

/// The guard taken at `earlier` is gone when `later` runs: `assert!` and `debug_assert!` test
/// their condition in an `if`, whose temporaries end before the message is formatted.
/// (`assert_eq!` keeps both operands alive while it formats, so it is not one of them.)
fn released_before(earlier: SyntaxNode<'_>, later: SyntaxNode<'_>) -> bool {
    earlier.ancestors().filter(|a| a.kind() == MACRO_CALL).any(|call| {
        matches!(macro_name(call), Some("assert" | "debug_assert"))
            && macro_args(call).is_some_and(|args| match args.split_first() {
                Some((condition, message)) => {
                    within(earlier, *condition)
                        && !within(later, *condition)
                        && message.iter().any(|m| within(later, *m))
                }
                None => false,
            })
    })
}

impl DoubleLock {
    fn run(cx: &mut Context<'_>) {
        if !crate::syntax::file_names_locks(cx.text()) {
            return;
        }
        for statement in cx.nodes_of(EXPR_STMT).chain(cx.nodes_of(LET_STMT)) {
            // Nested blocks hold statements of their own, whose temporaries end earlier.
            let locks: Vec<_> = std::iter::once(statement)
                .chain(descendants_within(statement, |n| {
                    !matches!(n.kind(), BLOCK | BLOCK_EXPR | CLOSURE_EXPR)
                }))
                .filter_map(MethodCall::of)
                .filter(|m| (m.named("lock") || m.named("write")) && m.arg_count() == 0)
                .filter(|m| !may_vary(m.receiver))
                .collect();
            if locks.len() < 2 {
                continue;
            }
            for (i, later) in locks.iter().enumerate().skip(1) {
                let Some(earlier) = locks[..i].iter().find(|e| {
                    same_tokens(e.receiver, later.receiver) && !released_before(e.receiver, later.receiver)
                }) else {
                    continue;
                };
                // A lock inside a closure runs later, after the statement's guards may be gone.
                if later
                    .receiver
                    .ancestors()
                    .take_while(|a| a.id() != statement.id())
                    .any(|a| a.kind() == CLOSURE_EXPR)
                {
                    continue;
                }
                let _ = earlier;
                cx.report(
                    later.receiver,
                    format!(
                        "`{}` is locked again while the guard from earlier in this statement is alive",
                        one_line_cut(cx, later.receiver)
                    ),
                )
                .emit();
                break;
            }
        }
    }
}
