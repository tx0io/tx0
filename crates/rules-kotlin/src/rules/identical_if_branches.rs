use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `if (fast) { run(x) } else { run(x) }`: the condition makes no difference, which usually
/// means that one branch was copied and not changed. Chains with `else if` are compared at
/// their last link only.
pub(crate) struct IdenticalIfBranches(RuleInfo);

impl IdenticalIfBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-if-branches",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "both branches of an `if` do the same thing",
        ))
    }
}

impl Default for IdenticalIfBranches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalIfBranches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            let (Some(then), Some(otherwise)) = if_branches(node) else { continue };
            if otherwise.kind() == IF_EXPR || !same_tokens(then, otherwise) || recovered(node) {
                continue;
            }
            let empty = then.kind() == BLOCK && then.first_child().is_none();
            if empty {
                continue;
            }
            let Some(condition) = if_condition(node) else { continue };
            cx.report(condition, "both branches of the `if` are the same")
                .label(otherwise, "same as the first branch")
                .emit();
        }
    }
}
