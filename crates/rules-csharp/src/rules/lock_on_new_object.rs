use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{IMPLICIT_OBJECT_CREATION, LOCK_STMT, OBJECT_CREATION};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::unparen;

/// `lock (new object())` locks a fresh object that no other thread can ever see: every
/// thread gets its own lock, and the block runs concurrently as if unlocked.
pub(crate) struct LockOnNewObject(RuleInfo);

impl LockOnNewObject {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-on-new-object",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `lock` takes an object created on the spot, so it excludes nobody",
        ))
    }
}

impl Default for LockOnNewObject {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LockOnNewObject {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(LOCK_STMT) {
            let Some(target) = stmt.first_child().map(unparen) else { continue };
            if target.kind() == OBJECT_CREATION || target.kind() == IMPLICIT_OBJECT_CREATION {
                cx.report(target, "this lock is a new object each time, so it excludes no other thread")
                    .emit();
            }
        }
    }
}
