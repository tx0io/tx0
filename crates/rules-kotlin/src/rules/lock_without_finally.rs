use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// After `lock.lock()`, an exception before `unlock()` leaves the lock held forever. The
/// pattern the `Lock` documentation gives is `lock()` followed at once by a `try` whose
/// `finally` calls `unlock()`; `withLock { }` does the same in one call.
pub(crate) struct LockWithoutFinally(RuleInfo);

impl LockWithoutFinally {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-without-finally",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency", "cwe-667"],
            "a lock is taken with `lock()` and the next statement is not a `try` that unlocks it in `finally`",
        ))
    }
}

impl Default for LockWithoutFinally {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LockWithoutFinally {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("lock") || call.arg_count() != 0 || !call.lambdas().is_empty() {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            if call.callee.kind() != DOT_EXPR || !matches!(receiver.kind(), NAME_REF | DOT_EXPR) {
                continue;
            }
            let Some(block) = node.parent().filter(|p| p.kind() == BLOCK) else { continue };
            let next = node.next_sibling();
            if next.is_some_and(|n| unlocks_in_finally(n, receiver)) {
                continue;
            }
            // Unlocking later in the same block without `try` is the case reported; a block
            // that never unlocks hands the lock to other code on purpose.
            let unlocked = statements(block)
                .iter()
                .any(|s| s.text_range().start > node.text_range().end && unlocks(*s, receiver));
            if !unlocked {
                continue;
            }
            cx.report(
                node,
                format!("`{}` is not followed by a `try` that unlocks in `finally`", one_line(node)),
            )
            .note("use `withLock { }`, or put the locked code in `try` and `unlock()` in `finally`")
            .emit();
        }
    }
}

/// Whether a statement is a `try` with a `finally` that unlocks `lock`.
fn unlocks_in_finally(statement: tx0_syntax::SyntaxNode<'_>, lock: tx0_syntax::SyntaxNode<'_>) -> bool {
    statement.kind() == TRY_EXPR && statement.child(FINALLY_CLAUSE).is_some_and(|f| unlocks(f, lock))
}

/// Whether code calls `unlock()` on `lock`.
fn unlocks(code: tx0_syntax::SyntaxNode<'_>, lock: tx0_syntax::SyntaxNode<'_>) -> bool {
    code.descendants()
        .filter_map(Call::of)
        .any(|c| c.name() == Some("unlock") && c.receiver().is_some_and(|r| same_tokens(r, lock)))
}
