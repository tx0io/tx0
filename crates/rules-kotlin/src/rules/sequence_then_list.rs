use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `items.asSequence().toList()` with nothing in between only copies the list. A sequence
/// pays off when operations come between the two calls.
pub(crate) struct SequenceThenList(RuleInfo);

impl SequenceThenList {
    pub(crate) fn new() -> Self {
        Self(info(
            "sequence-converted-back-at-once",
            Tier::Recommended,
            Level::Warning,
            &["performance"],
            "a collection is turned into a sequence and straight back into a list, which copies it for nothing",
        ))
    }
}

impl Default for SequenceThenList {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SequenceThenList {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if !matches!(call.name(), Some("toList" | "toSet" | "toMutableList")) || call.arg_count() != 0 {
                continue;
            }
            let Some(inner) = call.receiver().and_then(Call::of) else { continue };
            if inner.name() != Some("asSequence") || inner.arg_count() != 0 {
                continue;
            }
            cx.report(node, "`asSequence()` is followed directly by a conversion back").emit();
        }
    }
}
