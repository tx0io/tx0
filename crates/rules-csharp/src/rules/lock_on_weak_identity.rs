use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{INVOCATION_EXPR, LITERAL, LOCK_STMT, THIS_EXPR, TYPEOF_EXPR};
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::{Call, is_string_literal, unparen};

/// `lock (this)`, `lock (typeof(Cache))` and `lock ("name")` lock objects that any other code
/// can reach and lock as well: strings are interned and types are shared across the process.
/// Unrelated code then contends for the same lock or deadlocks with it. A private object
/// used only as a lock is safe.
pub(crate) struct LockOnWeakIdentity(RuleInfo);

impl LockOnWeakIdentity {
    pub(crate) fn new() -> Self {
        Self(info(
            "lock-on-weak-identity",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a `lock` takes an object that other code can lock too: `this`, a type or a string",
        ))
    }
}

impl Default for LockOnWeakIdentity {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for LockOnWeakIdentity {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(LOCK_STMT) {
            let Some(target) = stmt.first_child().map(unparen) else { continue };
            let what = match target.kind() {
                k if k == THIS_EXPR => "`this`",
                k if k == TYPEOF_EXPR => "a type object",
                k if k == LITERAL && is_string_literal(target) => "a string literal",
                k if k == INVOCATION_EXPR
                    && Call::of(target).is_some_and(|c| c.named("GetType") && c.arg_count() == 0) =>
                {
                    "a type object"
                }
                _ => continue,
            };
            cx.report(target, format!("locking {what}, which other code can lock as well"))
                .note("lock a private object used for nothing else")
                .emit();
        }
    }
}
