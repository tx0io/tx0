use crate::syntax::{calls_named, in_async};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `SaveChanges` waits for the database round trip on the calling thread. In an `async`
/// method that thread could serve other work meanwhile; `await SaveChangesAsync()` frees it.
pub(crate) struct SaveChangesInAsync(RuleInfo);

impl SaveChangesInAsync {
    pub(crate) fn new() -> Self {
        Self(info(
            "save-changes-in-async",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "an `async` method calls `SaveChanges`, which blocks on the database where `SaveChangesAsync` would not",
        ))
    }
}

impl Default for SaveChangesInAsync {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SaveChangesInAsync {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["SaveChanges"]) {
            if call.receiver.is_some() && in_async(call.node) {
                cx.report(call.node, "`SaveChanges` blocks inside an `async` method")
                    .note("await `SaveChangesAsync`")
                    .emit();
            }
        }
    }
}
