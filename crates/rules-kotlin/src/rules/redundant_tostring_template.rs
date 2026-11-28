use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `"id: ${id.toString()}"` is `"id: $id"`: a template converts its value with `toString()`
/// itself.
pub(crate) struct RedundantTostringTemplate(RuleInfo);

impl RedundantTostringTemplate {
    pub(crate) fn new() -> Self {
        Self(info(
            "redundant-tostring-in-template",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`toString()` is called inside a string template, which converts to a string anyway",
        ))
    }
}

impl Default for RedundantTostringTemplate {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RedundantTostringTemplate {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(LONG_TEMPLATE) {
            let Some(call) = node.first_child().and_then(Call::of) else { continue };
            if call.name() != Some("toString")
                || call.arg_count() != 0
                || !call.lambdas().is_empty()
                || call.callee.kind() != DOT_EXPR
            {
                continue;
            }
            let Some(receiver) = call.receiver() else { continue };
            let replacement = text(receiver).to_owned();
            cx.report(call.node, "`toString()` is called by the template already")
                .fix(
                    Applicability::Safe,
                    "remove `.toString()`",
                    vec![tx0_rule::replace(call.node, replacement)],
                )
                .emit();
        }
    }
}
