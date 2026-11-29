use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{SYNCHRONIZED_STMT, THIS_EXPR};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{Call, unparen};

/// `synchronized (getClass())` locks a different object in each subclass: an instance of
/// a subclass locks the subclass's `Class`, so code in the class and in its subclasses
/// does not exclude each other. Naming the class, `synchronized (Account.class)`, locks the
/// same object for all of them.
pub(crate) struct LockOnGetClass(RuleInfo);

impl LockOnGetClass {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-on-get-class",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a `synchronized` block locks `getClass()`, which differs between subclasses",
        ))
    }
}

impl Default for LockOnGetClass {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LockOnGetClass {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[SYNCHRONIZED_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(SYNCHRONIZED_STMT) {
            let Some(lock) = stmt.first_child().map(unparen) else { continue };
            let Some(call) = Call::of(lock) else { continue };
            let own = call.receiver.is_none_or(|r| r.kind() == THIS_EXPR && r.first_child().is_none());
            if !call.named("getClass") || call.arg_count() != 0 || !own {
                continue;
            }
            cx.report(lock, "`getClass()` is a different lock in each subclass")
                .note("lock the class literal, or a private lock object, instead")
                .emit();
        }
    }
}
