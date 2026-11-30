use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BLOCK, CONDITIONAL_EXPR, IDENT, IF_STMT, INSTANCEOF_EXPR, LITERAL, NAME_REF};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{recovered, same_tokens, unparen};

/// `if (c) { f(); } else { f(); }`: when every branch of an `if` does the same, the
/// condition decides nothing. Usually one branch was copied and not changed. The same goes
/// for a conditional expression whose two outcomes are the same, as `c ? x : x`.
///
/// A chain of `else if` branches is reported only when it ends in a plain `else` and every
/// branch is the same: giving each case its own branch even where two do the same is a
/// common way to list the cases. Empty blocks are left alone, and so are switches whose
/// cases all do the same, a common placeholder for cases still to come.
///
/// Some branches are the same on purpose. Conditions with `instanceof` are left alone,
/// since a pattern variable can give the same name a different meaning in each branch, as
/// are conditions that are a constant flag such as `DEBUG`, whose branches are kept apart
/// for builds that change it, and conditional expressions with literal outcomes and a
/// condition without any name, as `null != null ? 20 : 20`, which keeps a field from being
/// a constant that the compiler copies into other classes.
/// Others are kept apart with a comment that says why, often a note that one branch is
/// still to be done, which is why the rule is not in the default tier.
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

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[IF_STMT, CONDITIONAL_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for node in cx.nodes_of_kinds(&[IF_STMT, CONDITIONAL_EXPR]) {
            if node.kind() == IF_STMT && !is_else_if(node) {
                check_if(cx, node);
            } else if node.kind() == CONDITIONAL_EXPR {
                let parts: Vec<SyntaxNode<'_>> = node.children().collect();
                let [condition, then, otherwise] = parts.as_slice() else { continue };
                if !same_tokens(*then, *otherwise) || deliberate(*condition) || recovered(node) {
                    continue;
                }
                // `null != null ? 20 : 20` keeps a field from being a constant that the
                // compiler copies into other classes, and is how compiler tests are written.
                if unparen(*then).kind() == LITERAL && !condition.tokens().any(|t| t.kind() == IDENT) {
                    continue;
                }
                let value = cx.one_line(*then);
                cx.report(node, format!("both outcomes of this conditional expression are `{value}`")).emit();
            }
        }
    }
}

fn check_if(cx: &mut Context<'_>, head: SyntaxNode<'_>) {
    let Some(condition) = head.first_child() else { return };
    let mut branches = Vec::new();
    let mut link = head;
    let otherwise = loop {
        let mut parts = link.children();
        let (Some(test), Some(then), Some(otherwise)) = (parts.next(), parts.next(), parts.next()) else {
            return;
        };
        if deliberate(test) {
            return;
        }
        branches.push(then);
        if otherwise.kind() != IF_STMT {
            break otherwise;
        }
        link = otherwise;
    };
    let empty = otherwise.kind() == BLOCK && otherwise.first_child().is_none();
    if empty || recovered(head) || !branches.iter().all(|b| same_tokens(*b, otherwise)) {
        return;
    }
    let message = if branches.len() == 1 {
        "both branches of this `if` do the same"
    } else {
        "every branch of this `if` chain does the same"
    };
    cx.report(condition, message).label(otherwise, "same as the branch above").emit();
}

/// Whether an `if` statement is the `else` branch of another.
fn is_else_if(stmt: SyntaxNode<'_>) -> bool {
    stmt.parent().is_some_and(|p| p.kind() == IF_STMT && p.children().nth(2) == Some(stmt))
}

/// Whether a condition tests a type or is a constant flag, so that the same branches can
/// be meant.
fn deliberate(condition: SyntaxNode<'_>) -> bool {
    let flag = unparen(condition);
    let flag = flag.kind() == NAME_REF
        && flag.text().iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_');
    flag || condition.descendants().any(|n| n.kind() == INSTANCEOF_EXPR)
}
