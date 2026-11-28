use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::IF_STMT;

use super::info;
use crate::syntax::{may_vary, one_line, recovered, same_tokens, unparen};

/// `if (a) {} else if (a) {}`: a condition that repeats an earlier one of the same chain
/// is false whenever it is reached, so its branch never runs. Usually one of the two was
/// meant to test something else.
///
/// Between two conditions of a chain only the conditions run, so the chain is followed as
/// long as none of them can change what a later one reads: it ends at a condition that
/// calls, constructs, awaits, yields or assigns anything.
pub(crate) struct DuplicateCondition(RuleInfo);

impl DuplicateCondition {
    pub(crate) fn new() -> Self {
        Self(info(
            "duplicate-condition",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "a condition of an if-else chain repeats an earlier one",
        ))
    }
}

impl Default for DuplicateCondition {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for DuplicateCondition {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for first in cx.nodes_of(IF_STMT) {
            // Each chain is walked once, from its first `if`.
            if first.parent().is_some_and(|p| p.kind() == IF_STMT && p.children().nth(2) == Some(first)) {
                continue;
            }
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            let mut current = Some(first);
            while let Some(stmt) = current {
                let Some(condition) = stmt.first_child().map(unparen) else { break };
                if let Some(earlier) =
                    seen.iter().find(|s| same_tokens(**s, condition)).filter(|_| !recovered(condition))
                {
                    let text = one_line(cx, condition);
                    cx.report(
                        condition,
                        format!(
                            "`{text}` was already tested earlier in this chain, so this branch never runs"
                        ),
                    )
                    .label(*earlier, "tested here")
                    .emit();
                }
                if may_vary(condition) {
                    break;
                }
                seen.push(condition);
                current = stmt.children().nth(2).filter(|e| e.kind() == IF_STMT);
            }
        }
    }
}
