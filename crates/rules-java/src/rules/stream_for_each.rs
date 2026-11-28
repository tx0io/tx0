use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use super::support::calls_named;
use crate::syntax::{Call, unparen};

/// `items.stream().forEach(action)` builds a stream pipeline for what `items.forEach(action)`
/// does directly, and may visit the elements in another order.
///
/// Reported is `forEach` called directly on `stream()` without arguments.
pub(crate) struct StreamForEach(RuleInfo);

impl StreamForEach {
    pub(crate) fn new() -> Self {
        Self(info(
            "stream-for-each",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a stream is created only to call forEach, which the collection has itself",
        ))
    }
}

impl Default for StreamForEach {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StreamForEach {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["forEach"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut found = Vec::new();
        for (node, call) in calls_named(cx, &["forEach"]) {
            let on_stream = call
                .receiver
                .and_then(|r| Call::of(unparen(r)))
                .is_some_and(|s| s.named("stream") && s.arg_count() == 0 && s.receiver.is_some());
            if on_stream && call.arg_count() == 1 {
                found.push((node, "`forEach` of the collection does this without a stream"));
            }
        }
        for (node, message) in found {
            cx.report(node, message).emit();
        }
    }
}
