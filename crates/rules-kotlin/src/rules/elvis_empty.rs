use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `name ?: ""` and `items ?: emptyList()` replace `null` with an empty value, which is what
/// `orEmpty()` says by name.
pub(crate) struct ElvisEmpty(RuleInfo);

impl ElvisEmpty {
    pub(crate) fn new() -> Self {
        Self(info(
            "elvis-empty-default",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "`?: \"\"` or `?: emptyList()` spells out what `orEmpty()` does",
        ))
    }
}

impl Default for ElvisEmpty {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ElvisEmpty {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(BINARY_EXPR) {
            if operator(node).is_none_or(|op| op.kind() != ELVIS) {
                continue;
            }
            let Some((left, right)) = operands(node) else { continue };
            let empty = string_value(right) == Some("")
                || Call::of(unparen(right)).is_some_and(|c| {
                    c.callee.kind() == NAME_REF
                        && c.arg_count() == 0
                        && c.lambdas().is_empty()
                        && matches!(c.name(), Some("emptyList" | "emptySet" | "emptyMap" | "emptySequence"))
                });
            if !empty || !matches!(left.kind(), NAME_REF | DOT_EXPR | SAFE_EXPR | CALL_EXPR) {
                continue;
            }
            let replacement = format!("{}.orEmpty()", text(left));
            cx.report(node, "`orEmpty()` says this by name")
                .fix(Applicability::Safe, "use `orEmpty()`", vec![tx0_rule::replace(node, replacement)])
                .emit();
        }
    }
}
