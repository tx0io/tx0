use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::SYNCHRONIZED_STMT;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::scope::Scopes;
use crate::syntax::one_line;
use crate::types::{STRING, type_of};

/// `synchronized (name)` on a `String` or a boxed number locks an object that other code
/// may hold too: string literals are shared across the whole program, and `Integer.valueOf`
/// hands out the same cached box for small values. Unrelated code that happens to lock the
/// same value then blocks this code, or deadlocks with it. A private `final Object` used
/// only as a lock cannot be shared that way.
pub(crate) struct LockOnValue(RuleInfo);

impl LockOnValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-on-value",
            Tier::Default,
            Level::Warning,
            &["bug", "concurrency"],
            "a `synchronized` block locks a string or a boxed primitive, which other code may share",
        ))
    }
}

impl Default for LockOnValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LockOnValue {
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
            let Some(ty) = type_of(&scopes, lock) else { continue };
            let kind = if ty == STRING {
                "string"
            } else if ty.is_boxed() {
                "boxed value"
            } else {
                continue;
            };
            let text = one_line(cx, lock);
            cx.report(lock, format!("`{text}` is a {kind}, which other code may lock too"))
                .note("lock a private `final Object` that serves only as a lock")
                .emit();
        }
    }
}
