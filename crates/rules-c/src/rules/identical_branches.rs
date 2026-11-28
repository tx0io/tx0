use tx0_c::kind::{COMPOUND_STMT, CONDITIONAL_EXPR, EMPTY_STMT, IF_STMT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::{as_written, info};
use crate::scope::Scopes;
use crate::syntax::{is_directive, one_line, same_tokens};

/// `if (c) f(x); else f(x);` and `c ? a : a`: both branches do the same, so the condition
/// decides nothing. Usually one branch was copied and not changed.
///
/// An `else if` is not compared with the branch before it, only an `else` that ends a
/// chain. Branches with a directive inside are left alone, since what is compiled in each
/// may differ, and so are empty ones.
pub(crate) struct IdenticalBranches(RuleInfo);

impl IdenticalBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-branches",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "both branches of an if-else or a conditional expression are the same",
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT, CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for node in crate::syntax::nodes_of_kinds(cx, &[IF_STMT, CONDITIONAL_EXPR]) {
            let (at, then, otherwise) = match node.kind() {
                k if k == IF_STMT => {
                    let parts: Vec<_> = node.children().filter(|c| !is_directive(c.kind())).collect();
                    match parts.as_slice() {
                        [condition, then, otherwise] if otherwise.kind() != IF_STMT => {
                            (*condition, *then, *otherwise)
                        }
                        _ => continue,
                    }
                }
                k if k == CONDITIONAL_EXPR => {
                    let parts: Vec<_> = node.children().collect();
                    match parts.as_slice() {
                        [_, then, otherwise] => (node, *then, *otherwise),
                        _ => continue,
                    }
                }
                _ => continue,
            };
            if empty(then) || !same_tokens(then, otherwise) || !as_written(&scopes, node) {
                continue;
            }
            let what = if node.kind() == IF_STMT {
                "both branches of the `if` do the same".to_owned()
            } else {
                format!("both branches of the conditional expression are `{}`", one_line(cx, then))
            };
            cx.report(at, what)
                .label(otherwise, "the same as the first branch")
                .note("the condition makes no difference; one branch was probably meant to differ")
                .emit();
        }
    }
}

/// Whether a branch does nothing: `;` or `{}`.
fn empty(branch: SyntaxNode<'_>) -> bool {
    branch.kind() == EMPTY_STMT || (branch.kind() == COMPOUND_STMT && branch.first_child().is_none())
}
