use crate::cxx::{member_calls, text};
use crate::syntax::same_tokens;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Pairs of `m.lock()` and `m.unlock()` have to match on every path; a `return` or an exception
/// in between keeps the mutex locked. `std::lock_guard`, `std::unique_lock` and
/// `std::scoped_lock` unlock in their destructors.
pub(crate) struct ManualMutexLocking(RuleInfo);

impl ManualMutexLocking {
    pub(crate) fn new() -> Self {
        Self(info(
            "manual-mutex-locking",
            Tier::Strict,
            Level::Note,
            &["concurrency"],
            "a function calls `lock()` and `unlock()` on a mutex itself, which leaves it locked when an exception or early return comes between",
        ))
    }
}

impl Default for ManualMutexLocking {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ManualMutexLocking {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let calls = member_calls(cx, &[b"lock", b"unlock"]);
        for call in calls.iter().filter(|c| c.name == b"lock") {
            let Some(function) = crate::cxx::enclosing_function(call.call) else { continue };
            let unlocked = calls.iter().any(|u| {
                u.name == b"unlock"
                    && same_tokens(u.object, call.object)
                    && crate::cxx::enclosing_function(u.call) == Some(function)
            });
            if !unlocked || call.arguments().is_none_or(|a| !a.is_empty()) {
                continue;
            }
            let object = text(cx, call.object);
            cx.report(call.call, format!("`{object}` is locked and unlocked by hand"))
                .note("hold it with `std::lock_guard` or `std::unique_lock` for the scope that needs it")
                .emit();
        }
    }
}
