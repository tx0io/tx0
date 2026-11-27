use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{CONDITIONAL_EXPR, IDENT, IF_STMT};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{If, one_line, same_statements, same_tokens};

/// `if c: f()` with `else: f()`: when every branch of an `if` does the same, the
/// condition decides nothing. Usually one branch was copied and not changed. The same goes
/// for a conditional expression whose two outcomes are the same, as `x if c else x`.
///
/// A chain with `elif` branches is reported only when it ends in an `else` and every
/// branch is the same: giving each case its own branch even where two do the same is a
/// common way to list the cases.
///
/// Some branches are the same on purpose. Type checkers and compilers such as mypyc treat
/// the same code differently in each branch of a condition that tests `sys.version_info`,
/// `sys.platform`, `TYPE_CHECKING`, `isinstance` or `issubclass`, so those are left alone,
/// and so is a `match` whose cases all do the same, a common placeholder for cases still
/// to come. Others keep the branches apart with a comment that says why, which is why the
/// rule is not in the default tier.
pub(crate) struct IdenticalBranches(RuleInfo);

impl IdenticalBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-branches",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "every branch of an if-else or conditional expression is the same",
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
        for node in tree.root().descendants() {
            if node.kind() == IF_STMT {
                let Some(stmt) = If::of(node) else { continue };
                let Some(otherwise) = stmt.otherwise else { continue };
                let deliberate = stmt.branches.iter().any(|&(condition, _)| narrows(condition));
                let same = |&(_, block): &(SyntaxNode<'_>, SyntaxNode<'_>)| same_statements(block, otherwise);
                if deliberate || !stmt.branches.iter().all(same) {
                    continue;
                }
                let message = if stmt.branches.len() == 1 {
                    "both branches of this `if` do the same"
                } else {
                    "every branch of this `if` chain does the same"
                };
                cx.report(stmt.branches[0].0, message).label(otherwise, "same as the block above").emit();
            } else if node.kind() == CONDITIONAL_EXPR {
                let parts: Vec<_> = node.children().collect();
                let [then, _, otherwise] = parts.as_slice() else { continue };
                if same_tokens(*then, *otherwise) {
                    let value = one_line(cx, *then);
                    cx.report(node, format!("both outcomes of this conditional expression are `{value}`"))
                        .emit();
                }
            }
        }
    }
}

/// Whether a condition tests the version, platform or type of something, which tools
/// that read the code take into account.
fn narrows(condition: SyntaxNode<'_>) -> bool {
    condition.tokens().any(|t| {
        t.kind() == IDENT
            && [&b"version_info"[..], b"platform", b"TYPE_CHECKING", b"isinstance", b"issubclass"]
                .contains(&t.text())
    })
}
