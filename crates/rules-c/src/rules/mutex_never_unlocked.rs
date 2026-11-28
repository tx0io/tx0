use super::{info, library_function};
use crate::facts::{Calls, function_of};
use crate::scope::Scopes;
use crate::syntax::same_tokens;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `pthread_mutex_lock(&q->lock); if (q->n == 0) return -1; ...` with no
/// `pthread_mutex_unlock(&q->lock)` anywhere in the function: the function returns with
/// the mutex held, and the next thread that locks it waits forever. Functions that are
/// meant to return with the lock held are rare and say so in their name.
///
/// The function must not unlock the same argument, pass it to another call or contain
/// `unlock`, `release` or `lock` in its own name.
pub(crate) struct MutexNeverUnlocked(RuleInfo);

impl MutexNeverUnlocked {
    pub(crate) fn new() -> Self {
        Self(info(
            "mutex-never-unlocked",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-667"],
            "a function locks a mutex that nothing in the function unlocks",
        ))
    }
}

impl Default for MutexNeverUnlocked {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for MutexNeverUnlocked {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let locks = Calls::named(cx, &[b"pthread_mutex_lock", b"mtx_lock"]);
        if locks.is_empty() {
            return;
        }
        let mut reported: Vec<tx0_syntax::NodeId> = Vec::new();
        for lock in locks {
            if !library_function(&scopes, lock.name()) {
                continue;
            }
            let Some(function) = function_of(lock.node) else { continue };
            let Some((name, _)) = super::defined_name(function) else { continue };
            let lower = name.to_ascii_lowercase();
            if lower.contains("lock")
                || lower.contains("release")
                || lower.contains("acquire")
                || lower.contains("enter")
                || lower.contains("begin")
                || lower.contains("start")
            {
                continue;
            }
            let Some(arg) = lock.arguments().and_then(|a| a.first().copied()) else { continue };
            let passed_on = function.descendants().any(|n| {
                n.kind() == tx0_c::kind::CALL_EXPR
                    && n != lock.node
                    && n.descendants().any(|d| same_tokens(d, arg))
            });
            if passed_on || crate::syntax::has_directive(function) || reported.contains(&function.id()) {
                continue;
            }
            reported.push(function.id());
            let shown = crate::syntax::one_line(cx, arg);
            cx.report(lock.node, format!("`{shown}` is locked but never unlocked in `{name}`")).emit();
        }
    }
}
