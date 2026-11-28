use tx0_config::{Level, RuleInfo, Tier};
use tx0_go::kind::{ASSIGN_STMT, BANG, EQ, MINUS, PLUS, UNARY_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::one_line;

/// `x =+ 1`: an assignment whose sign is written against the `=` and apart from its
/// operand reads like `x += 1`, but assigns `+1`. The same holds for `=-` and `-=`, and
/// for `=!`, which assigns a negation where `!=` was meant.
///
/// Only that spacing is reported: `x = -1` and `x =-1` say what they do. Formatted code
/// never has it, so a finding is either a slip or code that was never formatted.
pub(crate) struct SwappedAssignOperator(RuleInfo);

impl SwappedAssignOperator {
    pub(crate) fn new() -> Self {
        Self(info(
            "swapped-assign-operator",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "`=+`, `=-` or `=!` is written where `+=`, `-=` or `!=` was likely meant",
        ))
    }
}

impl Default for SwappedAssignOperator {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SwappedAssignOperator {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[ASSIGN_STMT])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for stmt in cx.nodes_of(ASSIGN_STMT) {
            let Some(eq) = stmt.child_token(EQ) else { continue };
            let Some(value) = stmt.children().nth(1).and_then(single) else { continue };
            if value.kind() != UNARY_EXPR {
                continue;
            }
            let Some(sign) = value.first_token() else { continue };
            let (written, meant) = match sign.kind() {
                k if k == PLUS => ("+", "+="),
                k if k == MINUS => ("-", "-="),
                k if k == BANG => ("!", "!="),
                _ => continue,
            };
            let attached = sign.text_range().start == eq.text_range().end;
            let apart = sign.next_token().is_some_and(|t| t.text_range().start > sign.text_range().end);
            let Some(operand) = value.first_child().filter(|_| attached && apart) else { continue };
            let operand = one_line(cx, operand);
            cx.report(
                value,
                format!("`={written}` assigns `{written}{operand}`; `{meant}` may have been meant"),
            )
            .emit();
        }
    }
}

/// The only expression of an expression list.
fn single(list: SyntaxNode<'_>) -> Option<SyntaxNode<'_>> {
    let mut children = list.children();
    let only = children.next()?;
    children.next().is_none().then_some(only)
}
