use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// A `NullPointerException` thrown by hand looks like a failure of the runtime and says
/// nothing about which value was missing. `requireNotNull`, `checkNotNull` or an exception
/// with a message name the problem.
pub(crate) struct NpeThrown(RuleInfo);

impl NpeThrown {
    pub(crate) fn new() -> Self {
        Self(info(
            "npe-thrown-by-hand",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "code raises `NullPointerException` itself instead of naming the missing value",
        ))
    }
}

impl Default for NpeThrown {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NpeThrown {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(THROW_EXPR) {
            let Some(call) = node.first_child().map(unparen).and_then(Call::of) else { continue };
            if call.name() != Some("NullPointerException")
                || !matches!(call.callee.kind(), NAME_REF | DOT_EXPR)
            {
                continue;
            }
            cx.report(node, "a `NullPointerException` is thrown by hand")
                .note("use `requireNotNull`, `checkNotNull`, or an exception that names what is missing")
                .emit();
        }
    }
}
