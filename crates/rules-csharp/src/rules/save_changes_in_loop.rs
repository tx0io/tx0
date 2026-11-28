use crate::syntax::{calls_named, in_loop};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// Each call of `SaveChanges` or `SaveChangesAsync` opens a transaction and a round trip to
/// the database. Inside a loop over many items that is one transaction per item; adding all
/// of them and saving once after the loop is usually much faster and atomic.
pub(crate) struct SaveChangesInLoop(RuleInfo);

impl SaveChangesInLoop {
    pub(crate) fn new() -> Self {
        Self(info(
            "save-changes-in-loop",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "`SaveChanges` is called inside a loop, so each round trip saves one change",
        ))
    }
}

impl Default for SaveChangesInLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SaveChangesInLoop {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["SaveChanges", "SaveChangesAsync"]) {
            if call.receiver.is_some() && in_loop(call.node) {
                let name = String::from_utf8_lossy(call.name.text()).into_owned();
                cx.report(call.node, format!("`{name}` runs once per loop round"))
                    .note("save once after the loop")
                    .emit();
            }
        }
    }
}
