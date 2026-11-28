use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `System.gc()` asks the virtual machine for a full collection, which pauses the program for a
/// while and usually does worse than the collector's own scheduling. It is a hint at best and
/// is often turned off.
pub(crate) struct ExplicitGc(RuleInfo);

impl ExplicitGc {
    pub(crate) fn new() -> Self {
        Self(info(
            "explicit-garbage-collection",
            Tier::Strict,
            Level::Warning,
            &["performance"],
            "garbage collection is requested explicitly",
        ))
    }
}

impl Default for ExplicitGc {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ExplicitGc {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("gc") || call.arg_count() != 0 {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let runtime = receiver.kind() == CALL_EXPR
                && Call::of(receiver).is_some_and(|c| c.name() == Some("getRuntime"));
            if !names(receiver, "System") && !runtime {
                continue;
            }
            cx.report(call.callee, "an explicit garbage collection pauses the program for no reliable gain")
                .emit();
        }
    }
}
