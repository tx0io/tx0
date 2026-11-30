use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::{
    ASSIGN_EXPR, BANG, BINARY_EXPR, CONDITIONAL_EXPR, DO_STMT, EQ, FOR_STMT, IF_STMT, MINUS, PAREN_EXPR,
    PLUS, PREFIX_EXPR, WHILE_STMT,
};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::operation;

/// `x =+ 1` reads like `x += 1` but assigns `+1`, and `x =- 1` assigns `-1` where `x -= 1` was
/// meant. In a condition, `if (a =! b)` assigns a negation where `!=` was meant. Reported is
/// that spacing only: the sign written against the `=` and apart from its operand. `x = -1`
/// and `x =-1` say what they do. `=!` is reported only in a condition, as elsewhere, as in
/// `flag =! flag`, it is a way to write a toggle, and `!=` could not stand there. The fix for `=+` and `=-` swaps the two characters; it changes what the
/// code does, so it is a suggestion.
pub(crate) struct ReversedAssignOperator(RuleInfo);

impl ReversedAssignOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "reversed-assign-operator",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "an assignment is written `=+`, `=-` or `=!` where a compound operator was likely meant",
        ))
    }
}

impl Default for ReversedAssignOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ReversedAssignOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(ASSIGN_EXPR) {
            let Some(op) = operation(expr).filter(|op| op.operator == "=") else { continue };
            let value = op.right;
            if value.kind() != PREFIX_EXPR {
                continue;
            }
            let Some(sign) = value.first_token() else { continue };
            let (written, meant) = match sign.kind() {
                k if k == PLUS => ("+", "+="),
                k if k == MINUS => ("-", "-="),
                k if k == BANG => ("!", "!="),
                _ => continue,
            };
            let Some(eq) = sign.prev_token().filter(|eq| eq.kind() == EQ) else { continue };
            let attached = eq.text_range().end == sign.text_range().start;
            let apart = sign.next_token().is_some_and(|t| t.text_range().start > sign.text_range().end);
            let Some(operand) = value.first_child().filter(|_| attached && apart) else { continue };
            let operand = cx.one_line(operand);
            if written == "!" && !in_condition(expr) {
                continue;
            }
            let message = format!("`={written}` assigns `{written}{operand}`; `{meant}` may have been meant");
            let report = cx.report(value, message);
            if written == "!" {
                report.emit();
            } else {
                let span = Span::new(eq.text_range().start, sign.text_range().end);
                report
                    .fix(
                        Applicability::Suggestion,
                        format!("write `{meant}`"),
                        vec![Edit { span, replacement: meant.to_owned() }],
                    )
                    .emit();
            }
        }
    }
}

/// Whether an expression is the condition of an `if`, a loop or a `?:`, or part of one
/// joined with other operands, where `!=` could stand.
fn in_condition(expr: SyntaxNode<'_>) -> bool {
    let mut node = expr;
    while let Some(parent) = node.parent() {
        let kind = parent.kind();
        if kind == PAREN_EXPR || kind == BINARY_EXPR {
            node = parent;
            continue;
        }
        let first = parent.children().next().is_some_and(|c| c.id() == node.id());
        return match kind {
            k if k == IF_STMT || k == WHILE_STMT || k == CONDITIONAL_EXPR => first,
            k if k == DO_STMT || k == FOR_STMT => true,
            _ => false,
        };
    }
    false
}
