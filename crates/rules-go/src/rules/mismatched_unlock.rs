use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, CASE_CLAUSE, COMM_CLAUSE, DEFER_STMT, EXPR_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{arguments, may_vary, method_call, same_tokens, statement_call, statements};

/// `mu.Lock(); defer mu.Lock()` locks the mutex a second time when the function returns,
/// which blocks forever, and `mu.RLock(); defer mu.Unlock()` releases a write lock that is
/// not held, which is a fatal error. The deferred call was meant to be the matching
/// `Unlock` or `RUnlock`.
///
/// The two calls must be adjacent statements of one block, without arguments, on the same
/// receiver written the same way, and the receiver must be free of calls. Any type with
/// these methods is checked, since the methods mean the same on every lock of `sync` and on
/// the types that wrap them.
pub(crate) struct MismatchedUnlock(RuleInfo);

impl MismatchedUnlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "mismatched-unlock",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a lock is followed by a deferred call that locks again or releases the other kind of lock",
        ))
    }
}

impl Default for MismatchedUnlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MismatchedUnlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for kind in [BLOCK, CASE_CLAUSE, COMM_CLAUSE] {
            for list in cx.nodes_of(kind) {
                let stmts = statements(list);
                for pair in stmts.windows(2) {
                    let [first, second] = [pair[0], pair[1]];
                    if first.kind() != EXPR_STMT || second.kind() != DEFER_STMT {
                        continue;
                    }
                    let (Some((held, lock)), Some((released, unlock))) =
                        (lock_call(first), lock_call(second))
                    else {
                        continue;
                    };
                    if !same_tokens(held, released) || may_vary(held) {
                        continue;
                    }
                    let expected: &[u8] = match lock {
                        b"Lock" => b"Unlock",
                        b"RLock" => b"RUnlock",
                        _ => continue,
                    };
                    if unlock == expected || !matches!(unlock, b"Lock" | b"RLock" | b"Unlock" | b"RUnlock") {
                        continue;
                    }
                    let (lock, unlock, expected) = (
                        String::from_utf8_lossy(lock),
                        String::from_utf8_lossy(unlock),
                        String::from_utf8_lossy(expected),
                    );
                    let receiver = cx.text_of(held).to_owned();
                    let consequence = if unlock.ends_with("Lock") && !unlock.contains("Unlock") {
                        "locks it again when the function returns"
                    } else {
                        "releases a lock that is not held"
                    };
                    cx.report(second, format!("`{receiver}.{lock}` is followed by `defer {receiver}.{unlock}()`, which {consequence}"))
                        .note(format!("`defer {receiver}.{expected}()` releases what `{lock}` took"))
                        .emit();
                }
            }
        }
    }
}

/// The receiver and method of a statement that calls a method without arguments.
fn lock_call(stmt: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &[u8])> {
    let call = statement_call(stmt)?;
    let (receiver, method) = method_call(call)?;
    arguments(call).is_empty().then_some((receiver, method))
}
