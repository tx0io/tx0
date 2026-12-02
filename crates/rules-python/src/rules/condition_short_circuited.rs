use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    AND_KW, ASSERT_STMT, BINARY_EXPR, COMP_IF, CONDITIONAL_EXPR, ELIF_CLAUSE, IF_STMT, OR_KW, WHILE_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::api::{Keyword, keyword_constant};
use crate::syntax::unparen;

/// `if is_safe(target) or True:` is always true, and `if ready and False:` always false:
/// the constant decides the condition whatever the test next to it says, so the check
/// that was meant to guard the branch does nothing. It is often a temporary change to force
/// a branch that was left in.
///
/// Reported is a condition of `if`, `elif`, `while`, `assert`, a conditional expression or
/// a comprehension that joins a test with `True` by `or`, or with `False` by `and`. Bare
/// `if True:` and `if False:`, which switch code on and off openly, are left alone.
pub(crate) struct ConditionShortCircuited(RuleInfo);

impl ConditionShortCircuited {
    pub(crate) fn new() -> Self {
        Self(info(
            "condition-short-circuited",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a condition joins a test with `True` by `or` or with `False` by `and`, so the test decides nothing",
        ))
    }
}

impl Default for ConditionShortCircuited {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConditionShortCircuited {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).text(&["True", "False"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let mut conditions = Vec::new();
        for kind in [IF_STMT, ELIF_CLAUSE, WHILE_STMT, ASSERT_STMT, COMP_IF] {
            conditions.extend(cx.nodes_of(kind).filter_map(tx0_syntax::SyntaxNode::first_child));
        }
        conditions.extend(cx.nodes_of(CONDITIONAL_EXPR).filter_map(|n| n.children().nth(1)));
        conditions.sort_by_key(|n| n.id());
        for condition in conditions {
            let condition = unparen(condition);
            if condition.kind() != BINARY_EXPR {
                continue;
            }
            let (operator, constant, outcome) = if condition.child_token(OR_KW).is_some() {
                (OR_KW, Keyword::True, "true")
            } else if condition.child_token(AND_KW).is_some() {
                (AND_KW, Keyword::False, "false")
            } else {
                continue;
            };
            let mut operands = Vec::new();
            flatten(condition, operator, &mut operands);
            if operands.len() < 2 {
                continue;
            }
            let Some(literal) = operands.iter().copied().find(|o| keyword_constant(*o) == Some(constant))
            else {
                continue;
            };
            let text = cx.one_line(literal);
            cx.report(
                literal,
                format!("with `{text}`, this condition is always {outcome}, whatever the rest tests"),
            )
            .note("remove the constant, or the test if the branch is meant to run every time")
            .emit();
        }
    }
}

/// The operands of a chain of one boolean operator, in order.
fn flatten<'a>(expr: SyntaxNode<'a>, operator: tx0_syntax::SyntaxKind, out: &mut Vec<SyntaxNode<'a>>) {
    let expr = unparen(expr);
    if expr.kind() == BINARY_EXPR && expr.child_token(operator).is_some() {
        for child in expr.children() {
            flatten(child, operator, out);
        }
    } else {
        out.push(expr);
    }
}
