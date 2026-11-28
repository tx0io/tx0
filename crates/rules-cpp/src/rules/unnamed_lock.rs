use tx0_cpp::kind::EXPR_STMT;

use crate::cxx::std_calls;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::lock_guard<std::mutex>(m);`: the lock is a temporary without a name, destroyed at the
/// end of the statement, so the code after it runs unlocked. The lock needs a name to hold
/// until the end of its scope.
pub(crate) struct UnnamedLock(RuleInfo);

impl UnnamedLock {
    pub(crate) fn new() -> Self {
        Self(info(
            "unnamed-lock",
            Tier::Default,
            Level::Error,
            &["bug", "concurrency"],
            "a lock object is created as a temporary, which unlocks again at the end of the statement",
        ))
    }
}

impl Default for UnnamedLock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnnamedLock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let locks = std_calls(cx, &["lock_guard", "unique_lock", "scoped_lock", "shared_lock"]);
        for (call, name) in locks {
            let statement = call.call.parent().is_some_and(|p| p.kind() == EXPR_STMT);
            if !statement || call.arguments().is_none_or(|a| a.is_empty()) {
                continue;
            }
            cx.report(
                call.call,
                format!("this `std::{name}` is a temporary and unlocks at the end of the statement"),
            )
            .note("give the lock a name, as in `std::lock_guard<std::mutex> lock(m);`")
            .emit();
        }
    }
}
