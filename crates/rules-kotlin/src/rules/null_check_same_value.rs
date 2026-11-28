use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `if (value != null) value else null` and `if (value == null) null else value` are `value`:
/// the check changes nothing about the result. Usually something else was meant in one branch.
pub(crate) struct NullCheckSameValue(RuleInfo);

impl NullCheckSameValue {
    pub(crate) fn new() -> Self {
        Self(info(
            "null-check-returns-same",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`if (x != null) x else null` gives back `x` in both cases",
        ))
    }
}

impl Default for NullCheckSameValue {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NullCheckSameValue {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            let Some(condition) = if_condition(node).map(unparen) else { continue };
            let (Some(then), Some(otherwise)) = if_branches(node) else { continue };
            if condition.kind() != BINARY_EXPR {
                continue;
            }
            let Some(op) = operator(condition) else { continue };
            let Some((left, right)) = operands(condition) else { continue };
            let (value, null) = if is_literal(right, &[NULL_KW]) { (left, right) } else { (right, left) };
            if !is_literal(null, &[NULL_KW]) || may_vary(value) {
                continue;
            }
            let (kept, nulled) = match op.kind() {
                NEQ => (then, otherwise),
                EQ2 => (otherwise, then),
                _ => continue,
            };
            if !is_literal(nulled, &[NULL_KW]) || !same_tokens(unparen(kept), value) {
                continue;
            }
            let replacement = text(value).to_owned();
            cx.report(node, format!("the null check gives `{}` either way", one_line(value)))
                .fix(Applicability::Safe, "use the value itself", vec![tx0_rule::replace(node, replacement)])
                .emit();
        }
    }
}
