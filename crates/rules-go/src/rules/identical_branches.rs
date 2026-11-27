use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{BLOCK, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{If, same_tokens};

/// `if c { f() } else { f() }`: when every branch of an `if` does the same, the condition
/// decides nothing. Usually one branch was copied and not changed.
///
/// A plain `if` with an `else` is checked, and so is an `else if` chain that ends in a
/// plain `else`, but only as a whole: in a chain, giving each case its own branch even
/// where two do the same is a common way to list the cases, as code generators do. When
/// every branch of the chain is the same, though, none of its conditions matters. A chain
/// with an init statement after its first `if` is left alone, since the same text can then
/// refer to different variables in different branches.
///
/// Empty blocks are left alone, and so are switches whose cases all do the same: a switch
/// with one case and a `default` that do the same is a common placeholder for cases still
/// to come.
pub(crate) struct IdenticalBranches(RuleInfo);

impl IdenticalBranches {
    pub(crate) fn new() -> Self {
        let mut info = info(
            "identical-branches",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "every branch of an if-else is the same",
        );
        info.version = 2;
        Self(info)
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
        for head in tree.root().descendants().filter(standalone) {
            let Some(first) = If::of(head) else { continue };
            let (condition, then) = (first.condition, first.then);
            let Some((branches, otherwise)) = branches(first) else { continue };
            if then.first_child().is_none() || !branches.iter().all(|b| same_tokens(*b, otherwise)) {
                continue;
            }
            let message = if branches.len() == 1 {
                "both branches of this `if` do the same"
            } else {
                "every branch of this `if` chain does the same"
            };
            cx.report(condition, message).label(otherwise, "same as the block above").emit();
        }
    }
}

/// The blocks of a chain that ends in a plain `else`, and that block; `None` for a chain
/// without one, or with an init statement after the first `if`.
fn branches(first: If<'_>) -> Option<(Vec<SyntaxNode<'_>>, SyntaxNode<'_>)> {
    let mut branches = vec![first.then];
    let mut link = first;
    loop {
        match link.otherwise {
            Some(next) if next.kind() == IF_STMT => {
                link = If::of(next).filter(|n| n.init.is_none())?;
                branches.push(link.then);
            }
            Some(block) if block.kind() == BLOCK => return Some((branches, block)),
            _ => return None,
        }
    }
}
