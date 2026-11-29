use tx0_config::{Level, RuleInfo, Tier};
use tx0_kotlin::kind::*;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::*;

/// `if (a) ... else if (b) ... else if (a) ...`: the third branch runs only when `a` holds, but
/// then the first branch has already run. Usually one condition was meant to be different.
/// Conditions that call functions are left alone, as they may give different results.
pub(crate) struct DuplicateIfCondition(RuleInfo);

impl DuplicateIfCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-if-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition in a chain of `if` and `else if` repeats an earlier one, so its branch never runs",
        ))
    }
}

impl Default for DuplicateIfCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateIfCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of(IF_EXPR) {
            // Start at the head of a chain.
            if node
                .parent()
                .is_some_and(|p| p.kind() == IF_EXPR && if_branches(p).1.is_some_and(|e| e.id() == node.id()))
            {
                continue;
            }
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            let mut current = Some(node);
            while let Some(link) = current {
                let Some(condition) = if_condition(link).map(unparen) else { break };
                if !may_vary(condition) {
                    if let Some(earlier) = seen.iter().find(|e| same_tokens(**e, condition)) {
                        cx.report(
                            condition,
                            format!(
                                "the condition `{}` repeats an earlier one in the chain",
                                snippet(condition)
                            ),
                        )
                        .label(*earlier, "first tested here")
                        .emit();
                    }
                    seen.push(condition);
                }
                current = if_branches(link).1.filter(|e| e.kind() == IF_EXPR);
            }
        }
    }
}
