use crate::syntax::{calls_named, int_value, unparen};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `Assert.Equal(0, list.Count)` fails with "expected 0, actual 3"; `Assert.Empty(list)`
/// fails with the three elements, which shows what went wrong.
pub(crate) struct CountAssertedZero(RuleInfo);

impl CountAssertedZero {
    pub(crate) fn new() -> Self {
        Self(info(
            "count-asserted-zero",
            Tier::All,
            Level::Warning,
            &["style"],
            "an assertion compares a collection's count with 0, where `Assert.Empty` reports the elements on failure",
        ))
    }
}

impl Default for CountAssertedZero {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CountAssertedZero {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in calls_named(cx, &["Equal", "AreEqual"]) {
            if !call.receiver_is(&["Assert"]) {
                continue;
            }
            let args: Vec<_> = call.arguments().map(unparen).collect();
            if args.len() == 2
                && int_value(args[0]) == Some(0)
                && (args[1].text().ends_with(b".Count")
                    || args[1].text().ends_with(b".Count()")
                    || args[1].text().ends_with(b".Length"))
            {
                cx.report(call.node, "a count is compared with 0")
                    .note("assert that the collection is empty")
                    .emit();
            }
        }
    }
}
