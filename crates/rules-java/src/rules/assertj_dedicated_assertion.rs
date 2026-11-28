use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `assertThat(list.size()).isEqualTo(3)` fails with "expected 3 but was 2", while
/// `assertThat(list).hasSize(3)` also shows the list. Likewise `assertThat(x.isEmpty()).isTrue()`
/// for `isEmpty()`, `assertThat(a.equals(b)).isTrue()` for `isEqualTo` and
/// `assertThat(s.contains(t)).isTrue()` for `contains`.
///
/// Reported is `assertThat` of a call of `size`, `length`, `isEmpty`, `equals`, `contains`,
/// `startsWith` or `endsWith`, followed by `isEqualTo`, `isTrue` or `isFalse`.
pub(crate) struct AssertjDedicatedAssertion(RuleInfo);

impl AssertjDedicatedAssertion {
    pub(crate) fn new() -> Self {
        Self(info(
            "assertj-dedicated-assertion",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "an AssertJ assertion checks a derived boolean or size where a dedicated assertion would report the values",
        ))
    }
}

impl Default for AssertjDedicatedAssertion {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AssertjDedicatedAssertion {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["isEqualTo", "isTrue", "isFalse"]) {
            let Some(inner) = call
                .receiver
                .map(unparen)
                .and_then(Call::of)
                .filter(|c| c.named("assertThat") && c.arg_count() == 1)
            else {
                continue;
            };
            let Some(actual) = inner.arguments().next().map(unparen).and_then(Call::of) else { continue };
            let derived = ["size", "length", "isEmpty", "equals", "contains", "startsWith", "endsWith"]
                .iter()
                .any(|n| actual.named(n));
            let fits = if call.named("isEqualTo") {
                actual.named("size") || actual.named("length")
            } else {
                !actual.named("size") && !actual.named("length")
            };
            if derived && fits && actual.receiver.is_some() {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "a dedicated assertion would show the values that differ").emit();
        }
    }
}
