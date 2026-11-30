use tx0_c::kind::{
    AMP2, ASSIGN_EXPR, BANG, BINARY_EXPR, CALL_EXPR, EQ, EQ2, FUNCTION_DEF, GT_EQ, IF_STMT, LITERAL, LT,
    LT_EQ, NEQ, PAREN_EXPR, PIPE2, PREFIX_EXPR, WHILE_STMT,
};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::parts::text;
use super::{as_written, info};
use crate::facts::constant;
use crate::scope::{DeclKind, Scopes};
use crate::syntax::{operation, unparen};

/// `if (fd = open(path, O_RDONLY) < 0)`: the comparison binds tighter than the assignment,
/// so `fd` gets the truth value of `open(...) < 0`, 0 or 1, instead of the descriptor, and
/// every later use of `fd` works on standard input or output. The parentheses belong around
/// the assignment: `if ((fd = open(path, O_RDONLY)) < 0)`.
///
/// The assignment must be the condition of an `if` or `while`, or a part of it joined by
/// `&&`, `||` or `!`, its value a call compared with a constant that marks failure, as
/// `< 0`, `<= 0`, `>= 0`, `== -1` or `!= -1`, and the variable a local one that the function
/// uses again after the condition.
pub(crate) struct ComparisonAssignedToResult(RuleInfo);

impl ComparisonAssignedToResult {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-assigned-to-result",
            Tier::Recommended,
            Level::Warning,
            &["bug", "cwe-783"],
            "a variable meant to hold a call's result gets the truth value of comparing the result, for want of parentheses",
        ))
    }
}

impl Default for ComparisonAssignedToResult {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComparisonAssignedToResult {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let assignments: Vec<_> = cx.nodes_of(ASSIGN_EXPR).collect();
        for assignment in assignments {
            if assignment.child_token(EQ).is_none() {
                continue;
            }
            let Some(op) = operation(assignment) else { continue };
            if op.right.kind() != BINARY_EXPR {
                continue;
            }
            let Some(comparison) = operation(op.right) else { continue };
            if comparison.left.kind() != CALL_EXPR || !failure_test(comparison.op(), comparison.right) {
                continue;
            }
            let Some(condition) = condition_of(assignment) else { continue };
            let Some(decl) = scopes.decl_of(op.left).filter(|d| d.kind == DeclKind::Local) else { continue };
            let Some(function) = condition.ancestors().find(|a| a.kind() == FUNCTION_DEF) else { continue };
            let after = condition.text_range().end;
            let used_later = function
                .descendants()
                .skip_while(|n| n.text_range().start < after)
                .any(|n| scopes.decl_of(n) == Some(decl) && n.kind() == tx0_c::kind::NAME_REF);
            if !used_later || !as_written(&scopes, assignment) {
                continue;
            }
            let name = text(decl.name);
            let call = cx.one_line(comparison.left);
            cx.report(assignment, format!("`{name}` gets the result of the comparison, not of `{call}`"))
                .note(format!("put the assignment in parentheses: `({name} = {call})`"))
                .emit();
        }
    }
}

/// Whether a comparison with a constant tests a call for the failure many calls report by
/// a negative result: `< 0`, `<= 0`, `>= 0`, `== -1` or `!= -1`.
fn failure_test(op: tx0_syntax::SyntaxKind, bound: SyntaxNode<'_>) -> bool {
    let bound = unparen(bound);
    let literal = bound.kind() == LITERAL
        || (bound.kind() == PREFIX_EXPR && bound.first_child().is_some_and(|c| unparen(c).kind() == LITERAL));
    let Some(value) = constant(bound).filter(|_| literal) else { return false };
    ((op == LT || op == LT_EQ || op == GT_EQ) && value == 0) || ((op == EQ2 || op == NEQ) && value == -1)
}

/// The condition of an `if` or `while` an assignment is, or is part of through
/// parentheses, `!`, `&&` and `||`.
fn condition_of(assignment: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut node = assignment;
    loop {
        let parent = node.parent()?;
        let kind = parent.kind();
        let joins = kind == PAREN_EXPR
            || (kind == PREFIX_EXPR && parent.child_token(BANG).is_some())
            || (kind == BINARY_EXPR && operation(parent).is_some_and(|o| o.op() == AMP2 || o.op() == PIPE2));
        if joins {
            node = parent;
            continue;
        }
        return (kind == IF_STMT || kind == WHILE_STMT).then_some(node);
    }
}
