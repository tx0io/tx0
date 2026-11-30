use std::collections::HashMap;

use tx0_c::kind::{COMPOUND_STMT, EXPR_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{NodeId, SyntaxNode};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use crate::syntax::{Call, same_tokens};

/// `pthread_mutex_unlock(&m); ... pthread_mutex_unlock(&m);`: unlocking a mutex that the
/// thread does not hold is undefined for a normal mutex, and may release it while another
/// thread holds it, so two threads run the code it protects at once. Usually a lock was
/// lost, or an unlock was copied into a path that already had one.
///
/// Both calls must be statements of the same block with the same argument, and nothing
/// between them may lock, wait, jump, carry a label or call a function that is given the
/// same argument.
pub(crate) struct MutexUnlockedTwice(RuleInfo);

impl MutexUnlockedTwice {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutex-unlocked-twice",
            Tier::Strict,
            Level::Warning,
            &["bug", "concurrency", "cwe-765"],
            "a mutex is unlocked a second time in the same block without being locked in between",
        ))
    }
}

impl Default for MutexUnlockedTwice {
    fn default() -> Self {
        Self::new()
    }
}

/// The functions that unlock a mutex.
const UNLOCKS: &[&[u8]] =
    &[b"pthread_mutex_unlock", b"mtx_unlock", b"pthread_spin_unlock", b"pthread_rwlock_unlock"];

impl Rule for MutexUnlockedTwice {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).text(&["unlock"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let unlocks = Calls::named(cx, UNLOCKS);
        if unlocks.len() < 2 {
            return;
        }
        let scopes = Scopes::of(cx);
        let mut by_block: HashMap<NodeId, Vec<Call<'_>>> = HashMap::new();
        for second in unlocks {
            if !library_function(&scopes, second.name()) {
                continue;
            }
            let Some(stmt) = second.node.parent().filter(|p| p.kind() == EXPR_STMT) else { continue };
            let Some(block) = stmt.parent().filter(|p| p.kind() == COMPOUND_STMT) else { continue };
            let Some(arg) = second.arguments().and_then(|a| a.first().copied()) else { continue };
            let earlier = by_block.entry(block.id()).or_default();
            let first = earlier
                .iter()
                .rev()
                .find(|f| {
                    f.name() == second.name()
                        && f.arguments().and_then(|a| a.first().copied()).is_some_and(|a| same_tokens(a, arg))
                })
                .copied();
            earlier.push(second);
            let Some(first) = first else { continue };
            if relocked_between(block, first.node, second.node, arg) || !as_written(&scopes, second.node) {
                continue;
            }
            let shown = cx.one_line(arg);
            cx.report(
                second.node,
                format!("`{shown}` is unlocked again without being locked since the last unlock"),
            )
            .label(first.node, "unlocked here")
            .emit();
        }
    }
}

/// Whether anything between two calls in a block may lock the mutex again or leave the
/// straight line: a call given the mutex or with `lock` or `wait` in its name, a jump, a
/// label, a statement a macro makes or a directive.
fn relocked_between(
    block: SyntaxNode<'_>,
    first: SyntaxNode<'_>,
    second: SyntaxNode<'_>,
    arg: SyntaxNode<'_>,
) -> bool {
    let (start, end) = (first.text_range().end, second.text_range().start);
    block.descendants().any(|n| {
        let r = n.text_range();
        if r.start < start || r.end > end {
            return false;
        }
        let kind = n.kind();
        if kind == tx0_c::kind::CALL_EXPR {
            let named = Call::of(n).is_some_and(|c| {
                let lower = c.name().to_ascii_lowercase();
                lower.windows(4).any(|w| w == b"lock" || w == b"wait")
            });
            return named || n.descendants().any(|d| d != n && same_tokens(d, arg));
        }
        kind == tx0_c::kind::MACRO_STMT
            || crate::syntax::is_directive(kind)
            || [
                tx0_c::kind::LABELED_STMT,
                tx0_c::kind::RETURN_STMT,
                tx0_c::kind::GOTO_STMT,
                tx0_c::kind::BREAK_STMT,
                tx0_c::kind::CONTINUE_STMT,
            ]
            .contains(&kind)
    })
}
