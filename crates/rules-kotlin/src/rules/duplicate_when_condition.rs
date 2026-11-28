use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `when (code) { 1 -> a(); 2 -> b(); 1 -> c() }`: the second `1` can never be chosen, as the
/// first entry takes it. Usually one value was meant to be different. Conditions that call
/// functions are left alone.
pub(crate) struct DuplicateWhenCondition(RuleInfo);

impl DuplicateWhenCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-when-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a `when` condition repeats an earlier one, so its branch never runs for that value",
        ))
    }
}

impl Default for DuplicateWhenCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateWhenCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(WHEN_EXPR) {
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            for entry in node.children().filter(|c| c.kind() == WHEN_ENTRY) {
                if entry.child(WHEN_GUARD).is_some() {
                    continue;
                }
                for condition in entry.children().filter(|c| c.kind() == WHEN_CONDITION) {
                    if may_vary(condition) {
                        continue;
                    }
                    if let Some(earlier) = seen.iter().find(|e| same_tokens(**e, condition)) {
                        cx.report(
                            condition,
                            format!("the condition `{}` repeats an earlier entry", one_line(condition)),
                        )
                        .label(*earlier, "first tested here")
                        .emit();
                    }
                    seen.push(condition);
                }
            }
        }
    }
}
