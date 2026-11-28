use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{EXPR_STMT, FINALLY_CLAUSE, METHOD_CALL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{Call, enclosing, is_body, one_line, same_tokens};

/// `lock.lock(); work(); lock.unlock();` never releases the lock when `work()` throws: every
/// thread that asks for it afterwards blocks forever. The release belongs in a `finally`
/// block of a `try` that starts right after `lock()`.
///
/// Reported is a `lock()` whose method releases the same lock, but nowhere in a `finally`
/// block. A method that only acquires, leaving the release to another, is left alone.
pub(crate) struct UnlockOutsideFinally(RuleInfo);

impl UnlockOutsideFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "unlock-outside-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a lock is released outside a `finally` block, so an exception leaves it held",
        ))
    }
}

impl Default for UnlockOutsideFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnlockOutsideFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[EXPR_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(EXPR_STMT) {
            let Some(expr) = stmt.first_child().filter(|e| e.kind() == METHOD_CALL) else { continue };
            let Some(call) = Call::of(expr) else { continue };
            let Some(lock) = call.receiver.filter(|_| call.named("lock") && call.arg_count() == 0) else {
                continue;
            };
            let Some(body) = enclosing(stmt).last() else { continue };
            let unlocks: Vec<SyntaxNode<'_>> = body
                .descendants()
                .filter(|n| {
                    Call::of(*n).is_some_and(|c| {
                        c.named("unlock")
                            && c.arg_count() == 0
                            && c.receiver.is_some_and(|r| same_tokens(r, lock))
                    })
                })
                .collect();
            let in_finally = |n: &SyntaxNode<'_>| {
                n.ancestors().take_while(|a| *a != body && !is_body(*a)).any(|a| a.kind() == FINALLY_CLAUSE)
            };
            if unlocks.is_empty() || unlocks.iter().any(in_finally) {
                continue;
            }
            let text = one_line(cx, lock);
            cx.report(expr, format!("`{text}` is not released in a `finally` block"))
                .label(unlocks[0], "released here, but not when an exception is thrown")
                .note("release it in the `finally` block of a `try` that starts right after `lock()`")
                .emit();
        }
    }
}
