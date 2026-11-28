use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `AssertJ` applies `as`, `describedAs`, `withFailMessage` and `overridingErrorMessage` to
/// the assertions that follow them. Called after the assertion, they come too late: a
/// failure has already been reported with the default message.
///
/// Reported is one of these calls on a chain that starts at `assertThat` and has an
/// assertion method between the two.
pub(crate) struct DescriptionAfterAssertion(RuleInfo);

impl DescriptionAfterAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "description-after-assertion",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an AssertJ description or failure message is set after the assertion it was meant for, so it is never shown",
        ))
    }
}

impl Default for DescriptionAfterAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DescriptionAfterAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in
            calls_named(cx, &["as", "describedAs", "withFailMessage", "overridingErrorMessage"])
        {
            let mut current = call.receiver.map(unparen);
            let mut assertion_between = false;
            let mut rooted = false;
            while let Some(expr) = current {
                let Some(inner) = Call::of(expr) else { break };
                if inner.named("assertThat") {
                    rooted = true;
                    break;
                }
                let name = inner.name.text();
                if name.starts_with(b"is")
                    || name.starts_with(b"has")
                    || name.starts_with(b"contains")
                    || name.starts_with(b"starts")
                    || name.starts_with(b"ends")
                {
                    assertion_between = true;
                }
                current = inner.receiver.map(unparen);
            }
            if rooted && assertion_between {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this description comes after the assertion and is never shown").emit();
        }
    }
}
