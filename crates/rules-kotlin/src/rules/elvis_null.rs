use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `value ?: null` is `value`: the right side is used only when the left is null, and it is
/// null too. The operator was likely meant to give a default.
pub(crate) struct ElvisNull(RuleInfo);

impl ElvisNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "elvis-returns-null",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`?: null` gives `null` when the value is already `null`",
        ))
    }
}

impl Default for ElvisNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElvisNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            if operator(node).is_none_or(|op| op.kind() != ELVIS) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            if !is_literal(right, &[NULL_KW]) {
                continue;
            }
            let value = text(left).to_owned();
            cx.report(node, format!("`{} ?: null` is the same as `{}`", snippet(left), snippet(left)))
                .fix(Applicability::Safe, "remove `?: null`", vec![tx0_rule::replace(node, value)])
                .emit();
        }
    }
}
