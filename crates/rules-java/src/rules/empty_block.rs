use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, FINALLY_CLAUSE, IF_STMT, INITIALIZER, SYNCHRONIZED_STMT, TRY_STMT};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::decl::has_comment;

/// An empty block after `if`, `else`, a loop, `try`, `finally`, `synchronized` or an
/// initializer does nothing. Either code is missing, or the statement around it can go.
/// A comment in the block says that it is empty on purpose.
///
/// Empty `catch` blocks and method bodies have rules or reasons of their own and are not
/// reported here, nor are loops whose head does the work, as in `while (it.next() != x) {}`.
pub(crate) struct EmptyBlock(RuleInfo);

impl EmptyBlock {
    pub(crate) fn new() -> Self {
        Self(info(
            "empty-block",
            Tier::Recommended,
            Level::Warning,
            &["smell"],
            "a block of an `if`, `else`, `try`, `finally`, `synchronized` or initializer is empty",
        ))
    }
}

impl Default for EmptyBlock {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EmptyBlock {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BLOCK])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for block in cx.nodes_of(BLOCK) {
            if block.children().next().is_some() || has_comment(block) {
                continue;
            }
            let Some(parent) = block.parent() else { continue };
            let kind = parent.kind();
            let what = if kind == IF_STMT {
                if parent.children().nth(2) == Some(block) { "else" } else { "if" }
            } else if kind == TRY_STMT {
                "try"
            } else if kind == FINALLY_CLAUSE {
                "finally"
            } else if kind == SYNCHRONIZED_STMT {
                "synchronized"
            } else if kind == INITIALIZER {
                "initializer"
            } else {
                continue;
            };
            cx.report(block, format!("the `{what}` block is empty"))
                .note("add the missing code, remove the statement, or say in a comment why it is empty")
                .emit();
        }
    }
}
