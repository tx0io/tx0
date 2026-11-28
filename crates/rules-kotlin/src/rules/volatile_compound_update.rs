use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::scope::VarKind;
use crate::syntax::*;

/// `@Volatile var count = 0` makes each read and write visible to other threads, but `count++`
/// reads and then writes, and two threads can both read the old value. Updates are lost without
/// any error. An atomic type or a lock makes the update atomic.
pub(crate) struct VolatileCompoundUpdate(RuleInfo);

impl VolatileCompoundUpdate {
    pub(crate) fn new() -> Self {
        Self(info(
            "volatile-compound-update",
            Tier::Recommended,
            Level::Warning,
            &["bug", "concurrency"],
            "a `@Volatile` property is updated with `++` or `+=`, which is not atomic",
        ))
    }
}

impl Default for VolatileCompoundUpdate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VolatileCompoundUpdate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for var in scopes.vars() {
            if var.kind != VarKind::Property || !var.mutable {
                continue;
            }
            let decl = scopes.node(var.decl);
            if !annotations(decl).contains(&"Volatile") {
                continue;
            }
            for &write in &var.writes {
                let write = scopes.node(write);
                let compound = match write.kind() {
                    ASSIGNMENT => operator(write).is_some_and(|op| op.kind() != EQ),
                    _ => true,
                };
                if compound {
                    cx.report(write, format!("the update of the volatile `{}` is not atomic", var.name))
                        .note("another thread can write between the read and the write; use an atomic or a lock")
                        .emit();
                }
            }
        }
    }
}
