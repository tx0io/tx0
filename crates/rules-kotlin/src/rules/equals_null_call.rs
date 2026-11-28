use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `value.equals(null)` cannot be true: `equals` returns false for a null argument, and a null
/// receiver needs `?.`. A null check was meant: `value == null`.
pub(crate) struct EqualsNullCall(RuleInfo);

impl EqualsNullCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-null-call",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`equals(null)` is false for every receiver that is not null",
        ))
    }
}

impl Default for EqualsNullCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsNullCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(CALL_EXPR) {
            let Some(call) = Call::of(node) else { continue };
            if call.name() != Some("equals") || call.receiver().is_none() {
                continue;
            }
            let args = call.args();
            let [arg] = args.as_slice() else { continue };
            if !is_literal(*arg, &[NULL_KW]) {
                continue;
            }
            cx.report(node, "`equals(null)` is always false; a null check was meant")
                .note("write `== null`")
                .emit();
        }
    }
}
