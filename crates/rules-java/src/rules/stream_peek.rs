use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use tx0_java::kind::METHOD_CALL;

use super::support::calls_named;
use crate::syntax::unparen;

/// `peek` is meant for debugging. Its action may run for fewer elements than expected, or
/// not at all, when a later step such as `count`, `findFirst` or `limit` does not need
/// them; code that relies on its side effects breaks when the pipeline changes.
///
/// Reported is `peek` with one argument called on the result of another call.
pub(crate) struct StreamPeek(RuleInfo);

impl StreamPeek {
    pub(crate) fn new() -> Self {
        Self(info(
            "peek-in-pipeline",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a stream pipeline calls `peek`, whose action runs only for the elements the rest of the pipeline happens to pull",
        ))
    }
}

impl Default for StreamPeek {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StreamPeek {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["peek"]) {
            if call.arg_count() == 1 && call.receiver.is_some_and(|r| unparen(r).kind() == METHOD_CALL) {
                found.push(node);
            }
        }
        for node in found {
            cx.report(node, "the action of `peek` runs only for the elements later steps pull").emit();
        }
    }
}
