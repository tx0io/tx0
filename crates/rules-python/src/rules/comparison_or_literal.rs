use tx0_config::{Level, RuleInfo, Tier};
use tx0_python::kind::{
    ASSERT_STMT, BANG_EQ, BINARY_EXPR, COMP_IF, COMPARE_EXPR, CONDITIONAL_EXPR, ELIF_CLAUSE, EQ_EQ, FLOAT,
    IF_STMT, IN_KW, INT, LITERAL, OR_KW, STRING_LIT, WHILE_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{string_value, unparen};

/// `if answer == "y" or "yes":` reads as a test of two values, but Python joins
/// `answer == "y"` and `"yes"` with `or`, and a string that is not empty is true, so the
/// condition holds for every answer. `answer in ("y", "yes")` tests both.
///
/// Reported is a condition of `if`, `elif`, `while`, `assert`, a conditional expression or
/// a comprehension that is an `or` of a comparison with `==`, `!=` or `in` and a literal
/// that is always true: a string or bytes literal that is not empty, or a number that is
/// not zero. Values chosen with `or` outside conditions, as in `name = given or
/// "default"`, are left alone.
pub(crate) struct ComparisonOrLiteral(RuleInfo);

impl ComparisonOrLiteral {
    pub(crate) fn new() -> Self {
        Self(info(
            "comparison-or-literal",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a condition joins a comparison and a literal with `or`, so it is always true",
        ))
    }
}

impl Default for ComparisonOrLiteral {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ComparisonOrLiteral {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR]).text(&[" or "])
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
            if condition.kind() != BINARY_EXPR || condition.child_token(OR_KW).is_none() {
                continue;
            }
            let mut operands = Vec::new();
            flatten_or(condition, &mut operands);
            if !operands.iter().any(|o| comparison(*o)) {
                continue;
            }
            let Some(literal) = operands.iter().copied().find(|o| always_true(*o)) else { continue };
            let text = cx.one_line(literal);
            cx.report(
                literal,
                format!("`{text}` is always true, so this condition holds whatever is compared"),
            )
            .note("to compare with several values, write `x in (a, b)` or repeat the comparison")
            .emit();
        }
    }
}

/// The operands of a chain of `or`, in order.
fn flatten_or<'a>(expr: SyntaxNode<'a>, out: &mut Vec<SyntaxNode<'a>>) {
    let expr = unparen(expr);
    if expr.kind() == BINARY_EXPR && expr.child_token(OR_KW).is_some() {
        for child in expr.children() {
            flatten_or(child, out);
        }
    } else {
        out.push(expr);
    }
}

/// Whether an expression compares with `==`, `!=` or `in`.
fn comparison(expr: SyntaxNode<'_>) -> bool {
    expr.kind() == COMPARE_EXPR && expr.child_tokens().any(|t| [EQ_EQ, BANG_EQ, IN_KW].contains(&t.kind()))
}

/// Whether an expression is a literal whose truth value is always true.
fn always_true(expr: SyntaxNode<'_>) -> bool {
    match expr.kind() {
        k if k == STRING_LIT => string_value(expr).is_some_and(|v| !v.value.is_empty()),
        k if k == LITERAL => expr.first_token().is_some_and(|t| {
            [INT, FLOAT].contains(&t.kind())
                && !t.text().contains(&b'e')
                && t.text().iter().any(|c| c.is_ascii_digit() && *c != b'0')
        }),
        _ => false,
    }
}
