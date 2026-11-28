use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};

use super::info;
use crate::syntax::*;

/// `when (x) { is Done -> finish() }` with one branch, or with only an `else`, is an `if`
/// written at length. Reported for `when` with one entry besides an optional `else`, used as a
/// statement.
pub(crate) struct SingleBranchWhen(RuleInfo);

impl SingleBranchWhen {
    pub(crate) fn new() -> Self {
        Self(info(
            "single-branch-when",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a `when` has a single branch, which reads more simply as an `if`",
        ))
    }
}

impl Default for SingleBranchWhen {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SingleBranchWhen {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(WHEN_EXPR) {
            let entries: Vec<_> = node.children().filter(|c| c.kind() == WHEN_ENTRY).collect();
            let conditional = entries.iter().filter(|e| e.child_token(ELSE_KW).is_none()).count();
            if entries.is_empty()
                || entries.len() > 2
                || conditional > 1
                || entries.len() == 2 && conditional != 1
            {
                continue;
            }
            if entries.len() == 2 || !is_discarded(node) {
                continue;
            }
            cx.report(node.child(WHEN_SUBJECT).unwrap_or(node), "this `when` has a single branch")
                .note("write it as an `if`")
                .emit();
        }
    }
}
