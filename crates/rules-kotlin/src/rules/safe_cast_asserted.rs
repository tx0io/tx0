use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `as?` gives `null` when the cast fails, and `!!` then throws a `NullPointerException`
/// that says nothing about types. `x as T` throws a `ClassCastException` that names both.
pub(crate) struct SafeCastAsserted(RuleInfo);

impl SafeCastAsserted {
    pub(crate) fn new() -> Self {
        Self(info(
            "safe-cast-then-assert",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "`(x as? T)!!` turns a failed cast into a `NullPointerException` instead of a `ClassCastException`",
        ))
    }
}

impl Default for SafeCastAsserted {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SafeCastAsserted {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(POSTFIX_EXPR) {
            if node.last_token().is_none_or(|t| t.kind() != BANG2) {
                continue;
            }
            let Some(inner) = node.first_child().map(unparen) else { continue };
            if inner.kind() != AS_EXPR || operator(inner).is_none_or(|op| op.kind() != AS_SAFE) {
                continue;
            }
            cx.report(node, "a failed cast becomes a `NullPointerException`").note("use `as`").emit();
        }
    }
}
