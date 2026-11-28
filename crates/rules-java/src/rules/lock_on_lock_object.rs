use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::SYNCHRONIZED_STMT;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::one_line;
use crate::types::is_class;

/// `synchronized (lock)` on a `ReentrantLock` takes the object's built-in monitor, which
/// has nothing to do with the lock it implements: code that calls `lock.lock()` is not
/// excluded. `lock.lock()` with `unlock()` in a `finally` block uses the lock.
pub(crate) struct LockOnLockObject(RuleInfo);

impl LockOnLockObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-on-lock-object",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a `synchronized` block takes the monitor of a `java.util.concurrent` lock instead of the lock",
        ))
    }
}

impl Default for LockOnLockObject {
    fn default() -> Self {
        Self::new()
    }
}

const LOCKS: [&str; 6] = [
    "java.util.concurrent.locks.Lock",
    "java.util.concurrent.locks.ReentrantLock",
    "java.util.concurrent.locks.ReadWriteLock",
    "java.util.concurrent.locks.ReentrantReadWriteLock",
    "java.util.concurrent.locks.StampedLock",
    "java.util.concurrent.Semaphore",
];

impl Rule for LockOnLockObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SYNCHRONIZED_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for stmt in cx.nodes_of(SYNCHRONIZED_STMT) {
            let Some(lock) = stmt.first_child() else { continue };
            if !LOCKS.iter().any(|q| is_class(&scopes, lock, q)) {
                continue;
            }
            let text = one_line(cx, lock);
            cx.report(lock, format!("this takes the monitor of `{text}`, not the lock it implements"))
                .note("call its `lock()` and `unlock()` methods instead")
                .emit();
        }
    }
}
