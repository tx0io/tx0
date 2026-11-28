use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `allMatch`, `allSatisfy`, `doesNotContain` and `noneMatch` hold for an empty
/// collection. When the collection is empty because of a bug, the test still passes;
/// `isNotEmpty()` before them makes it fail.
///
/// Reported is one of these on a chain that starts at `assertThat` and has no
/// `isNotEmpty`, `hasSize` or `hasSizeGreaterThan` before it.
pub(crate) struct VacuousElementAssertion(RuleInfo);

impl VacuousElementAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "vacuous-element-assertion",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "an AssertJ assertion about all elements, or about an element missing, passes on an empty collection without checking that it has elements",
        ))
    }
}

impl Default for VacuousElementAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VacuousElementAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["allMatch", "allSatisfy", "doesNotContain", "noneMatch"]) {
            let mut current = call.receiver.map(unparen);
            let mut guarded = false;
            let mut rooted = false;
            while let Some(expr) = current {
                let Some(inner) = Call::of(expr) else { break };
                if inner.named("assertThat") {
                    rooted = true;
                    break;
                }
                if inner.named("isNotEmpty")
                    || inner.name.text().starts_with(b"hasSize")
                    || inner.named("contains")
                {
                    guarded = true;
                }
                current = inner.receiver.map(unparen);
            }
            if rooted && !guarded {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "this passes on an empty collection").emit();
        }
    }
}
