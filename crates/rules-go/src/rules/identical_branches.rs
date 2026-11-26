use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{If, same_tokens};

/// `if c { f() } else { f() }`: when both branches of an `if` are the same, the condition
/// decides nothing. Usually one branch was copied and not changed.
///
/// Only an `if` with a plain `else` that is not part of an `else if` chain is checked: in a
/// chain, giving each case its own branch even where two do the same is a common way to
/// list the cases, as code generators do. Empty blocks are left alone.
pub(crate) struct IdenticalBranches(RuleInfo);

impl IdenticalBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-branches",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "both branches of an if-else are the same",
        ))
    }
}

impl Default for IdenticalBranches {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IdenticalBranches {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let tree = cx.tree();
        let standalone =
            |n: &SyntaxNode<'_>| n.kind() == IF_STMT && n.parent().is_none_or(|p| p.kind() != IF_STMT);
        for stmt in tree.root().descendants().filter(standalone).filter_map(If::of) {
            let Some(otherwise) = stmt.otherwise.filter(|n| n.kind() == BLOCK) else { continue };
            if stmt.then.first_child().is_some() && same_tokens(stmt.then, otherwise) {
                cx.report(stmt.condition, "both branches of this `if` do the same")
                    .label(otherwise, "same as the block above")
                    .emit();
            }
        }
    }
}
