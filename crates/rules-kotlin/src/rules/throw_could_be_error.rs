use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `error(message)` throws an `IllegalStateException` with the message, in fewer words.
pub(crate) struct ThrowCouldBeError(RuleInfo);

impl ThrowCouldBeError {
    pub(crate) fn new() -> Self {
        Self(info(
            "throw-state-exception",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`throw IllegalStateException(message)` spells out what `error(message)` does",
        ))
    }
}

impl Default for ThrowCouldBeError {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ThrowCouldBeError {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(THROW_EXPR) {
            let Some(call) = node.first_child().map(unparen).and_then(Call::of) else { continue };
            if call.name() != Some("IllegalStateException")
                || call.callee.kind() != NAME_REF
                || call.arg_count() != 1
            {
                continue;
            }
            let Some(message) = call.arg(0, "message") else { continue };
            let replacement = format!("error({})", text(message));
            cx.report(node, "`error(...)` throws this exception")
                .fix(Applicability::Safe, "use `error`", vec![tx0_rule::replace(node, replacement)])
                .emit();
        }
    }
}
