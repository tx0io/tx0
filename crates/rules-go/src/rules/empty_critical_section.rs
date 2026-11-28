use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, CASE_CLAUSE, COMM_CLAUSE, EXPR_STMT};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{arguments, may_vary, method_call, same_tokens, statement_call, statements};

/// `mu.Lock(); mu.Unlock()`: nothing happens while the lock is held. Usually the work that
/// the lock should protect was moved away, or `defer` was forgotten before `Unlock`.
/// Waiting until other holders are done is a deliberate use, rare enough to mark with a
/// suppression.
///
/// The two calls must be adjacent statements of one block, without arguments, on the same
/// receiver written the same way, and `Lock` must be followed by `Unlock` or `RLock` by
/// `RUnlock`.
pub(crate) struct EmptyCriticalSection(RuleInfo);

impl EmptyCriticalSection {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-critical-section",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a lock is released right after it is taken, protecting nothing",
        ))
    }
}

impl Default for EmptyCriticalSection {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyCriticalSection {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::ALWAYS.text(&["Lock"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        // Both calls name a method that ends in `Lock`.
        if !cx.text().contains("Lock") {
            return;
        }
        for kind in [BLOCK, CASE_CLAUSE, COMM_CLAUSE] {
            for list in cx.nodes_of(kind) {
                let stmts = statements(list);
                for pair in stmts.windows(2) {
                    let (Some((held, lock)), Some((released, unlock))) =
                        (lock_call(pair[0]), lock_call(pair[1]))
                    else {
                        continue;
                    };
                    if !matches!((lock, unlock), (b"Lock", b"Unlock") | (b"RLock", b"RUnlock"))
                        || !same_tokens(held, released)
                        || may_vary(held)
                    {
                        continue;
                    }
                    let receiver = cx.text_of(held).to_owned();
                    let unlock = String::from_utf8_lossy(unlock);
                    cx.report(
                        pair[1],
                        format!("`{receiver}.{unlock}` right after locking leaves nothing protected"),
                    )
                    .label(pair[0], "locked here")
                    .emit();
                }
            }
        }
    }
}

/// The receiver and method of an expression statement that calls a method without
/// arguments.
fn lock_call(stmt: SyntaxNode<'_>) -> Option<(SyntaxNode<'_>, &[u8])> {
    if stmt.kind() != EXPR_STMT {
        return None;
    }
    let call = statement_call(stmt)?;
    let (receiver, method) = method_call(call)?;
    arguments(call).is_empty().then_some((receiver, method))
}
