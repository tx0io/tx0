use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BANG_EQ, BINARY_EXPR, BLOCK, IF_STMT, NAME};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{If, after_comment, error_like, operator, unparen};

/// `if cond {} else { work() }` or `else {}`: an empty branch does nothing, so either the
/// condition can be turned around and the branch dropped, or code that was meant to go
/// there is missing. A comment in the branch says which.
///
/// Blocks of `if` and `else` with no statements and no comment are reported. The empty
/// check of an error, `if err != nil {}`, is left to the rule `empty-error-check`, and
/// loops with empty bodies to `busy-wait`.
pub(crate) struct EmptyBranch(RuleInfo);

impl EmptyBranch {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-branch",
            Tier::Strict,
            Level::Warning,
            &["maintainability"],
            "a branch of an `if` or `else` is empty and has no comment",
        ))
    }
}

impl Default for EmptyBranch {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyBranch {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(IF_STMT) {
            let Some(parts) = If::of(stmt) else { continue };
            let condition = unparen(parts.condition);
            let error_check = condition.kind() == BINARY_EXPR
                && operator(condition) == Some(BANG_EQ)
                && condition.first_child().is_some_and(|l| l.kind() == NAME && error_like(l.text()));
            let mut blocks = vec![(parts.then, "the branch of this `if` is empty")];
            if let Some(otherwise) = parts.otherwise.filter(|o| o.kind() == BLOCK) {
                blocks.push((otherwise, "this `else` is empty"));
            }
            for (block, message) in blocks {
                let empty = block.children().next().is_none()
                    && block.last_token().is_some_and(|t| !after_comment(t));
                if empty && !(error_check && block == parts.then && parts.otherwise.is_none()) {
                    cx.report(block, message)
                        .note("drop the branch, or say in a comment why it does nothing")
                        .emit();
                }
            }
        }
    }
}
