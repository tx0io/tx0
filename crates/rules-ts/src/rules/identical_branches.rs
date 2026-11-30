use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;
use tx0_ts::kind::{
    BLOCK, CALL_EXPR, CONDITIONAL_EXPR, IDENT, IF_STMT, IN_KW, INSTANCEOF_KW, NAME_REF, QUESTION, TYPEOF_KW,
};

use super::info;
use crate::syntax::{Constant, constant, operation, recovered, same_tokens, unparen};

/// `if (c) { f(); } else { f(); }`: when every branch of an `if` does the same, the
/// condition decides nothing. Usually one branch was copied and not changed. The same goes
/// for a conditional expression whose two outcomes are the same, as `c ? x : x`.
///
/// A chain of `else if` branches is reported only when it ends in a plain `else` and every
/// branch is the same: giving each case its own branch even where two do the same is a
/// common way to list the cases. Empty blocks are left alone, and so are switches whose
/// cases all do the same, a common placeholder for cases still to come.
///
/// Some branches are the same on purpose. In TypeScript the same code can mean different
/// things where a condition narrows a type, as `typeof x === "string"`, `x instanceof T`,
/// `"key" in x`, a comparison with a string or boolean literal, or a call of a type guard
/// named like `isArray`, so conditions with any of these are left alone. So are conditions
/// that are a build flag such as `__DEV__` or `DEBUG`, whose branches are kept apart for
/// builds that change them. A conditional expression with literal outcomes and a condition
/// without any name, as `true ? 1 : 1`, is left alone too: it keeps a value from being a
/// constant, and is how tests of compilers and minifiers are written.
pub(crate) struct IdenticalBranches(RuleInfo);

impl IdenticalBranches {
    pub(crate) fn new() -> Self {
        Self(info(
            "identical-branches",
            Tier::Default,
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
            if node.kind() == IF_STMT && !is_else_if(node) {
                check_if(cx, node);
            } else if node.kind() == CONDITIONAL_EXPR && node.child_token(QUESTION).is_some() {
                let parts: Vec<SyntaxNode<'_>> = node.children().collect();
                let [condition, then, otherwise] = parts.as_slice() else { continue };
                if !same_tokens(*then, *otherwise) || deliberate(*condition) || recovered(node) {
                    continue;
                }
                // `true ? 1 : 1` keeps a value from being a constant, and is how tests of
                // compilers and minifiers are written.
                if constant(*then).is_some() && !condition.tokens().any(|t| t.kind() == IDENT) {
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

/// Whether a condition may narrow a type or is a build flag, so that the same branches can
/// be meant.
fn deliberate(condition: SyntaxNode<'_>) -> bool {
    let narrowing = condition.descendants().any(|n| {
        if n.child_tokens().any(|t| [TYPEOF_KW, INSTANCEOF_KW, IN_KW].contains(&t.kind())) {
            return true;
        }
        if n.kind() == CALL_EXPR {
            let name = n.first_child().and_then(SyntaxNode::last_token).filter(|t| t.kind() == IDENT);
            return name.is_some_and(|t| {
                t.text().strip_prefix(b"is").is_some_and(|r| r.first().is_some_and(u8::is_ascii_uppercase))
            });
        }
        operation(n).is_some_and(|op| {
            ["===", "!==", "==", "!="].contains(&op.operator)
                && (discriminant(op.left) || discriminant(op.right))
        })
    });
    let flag = unparen(condition);
    let flag = flag.kind() == NAME_REF
        && flag.text().iter().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || *b == b'_');
    narrowing || flag
}

/// Whether an expression is a string or boolean literal, the values that tell the members
/// of a union type apart.
fn discriminant(expr: SyntaxNode<'_>) -> bool {
    matches!(constant(expr), Some(Constant::String(_) | Constant::Bool(_)))
}
