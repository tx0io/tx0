use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::IF_STMT;
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{may_vary, one_line, recovered, same_tokens, unparen};

/// `if (a) {} else if (a) {}`: a condition that repeats an earlier one of the same chain is
/// false whenever it is reached, so its branch never runs. Usually one of the two was meant
/// to test something else.
///
/// Between two conditions of a chain only conditions run. The chain is followed only as
/// long as no condition can change what a later one reads: it ends at a condition that
/// calls a method, creates an object, assigns or increments.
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

    fn check(&self, cx: &mut Context<'_>) {
        let heads = cx.nodes_of(IF_STMT).filter(|n| !is_else_if(*n));
        for head in heads {
            // Every link of a chain lies in the statement of its head, so whether the parser
            // recovered around it is the same for all links and is asked once per chain.
            if recovered(head) {
                continue;
            }
            let mut seen: Vec<SyntaxNode<'_>> = Vec::new();
            let mut link = Some(head);
            while let Some(stmt) = link {
                let Some(condition) = stmt.first_child().map(unparen) else { break };
                if may_vary(condition) {
                    break;
                }
                if let Some(&earlier) = seen.iter().find(|earlier| same_tokens(**earlier, condition)) {
                    let text = one_line(cx, condition);
                    cx.report(
                        condition,
                        format!("the condition `{text}` repeats an earlier one of the chain"),
                    )
                    .label(earlier, "first tested here")
                    .note("a branch whose condition was false before cannot run")
                    .emit();
                }
                seen.push(condition);
                link = stmt.children().nth(2).filter(|e| e.kind() == IF_STMT);
            }
        }
    }
}

/// Whether an `if` statement is the `else` branch of another.
fn is_else_if(stmt: SyntaxNode<'_>) -> bool {
    stmt.parent().is_some_and(|p| p.kind() == IF_STMT && p.children().nth(2) == Some(stmt))
}
