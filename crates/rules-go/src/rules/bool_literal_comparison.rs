use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::Applicability;
use tx0_go::kind::{
    AMP_AMP, BANG, BANG_EQ, BINARY_EXPR, EQ_EQ, GT, GT_EQ, LT, LT_EQ, NAME, PIPE_PIPE, UNARY_EXPR,
};
use tx0_rule::{Context, Rule, Triggers, replace};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::syntax::{operator, unparen};

/// `ok == true`, `done != false`: comparing with a boolean literal says the same as the
/// value itself or its negation, in more words.
///
/// This rule is in the strict tier because without types it cannot tell a `bool` from an
/// interface holding one, where `v == true` is the right test. The fix is safe when the
/// operand is a comparison or a logical expression, which is always a `bool`; otherwise it
/// is offered as unsafe.
pub(crate) struct BoolLiteralComparison(RuleInfo);

impl BoolLiteralComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "bool-literal-comparison",
            Tier::Strict,
            Level::Warning,
            &["style"],
            "a value is compared with `true` or `false`",
        ))
    }
}

impl Default for BoolLiteralComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for BoolLiteralComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operator(expr) else { continue };
            if op != EQ_EQ && op != BANG_EQ {
                continue;
            }
            let operands: Vec<SyntaxNode<'_>> = expr.children().collect();
            let [left, right] = operands.as_slice() else { continue };
            let (value, literal) = match (literal(*left), literal(*right)) {
                (None, Some(literal)) => (*left, literal),
                (Some(literal), None) => (*right, literal),
                _ => continue,
            };
            let name = if literal { "true" } else { "false" };
            let (message, replacement) = if literal == (op == EQ_EQ) {
                (format!("the comparison with `{name}` can be left out"), cx.text_of(value).to_owned())
            } else {
                (format!("the comparison with `{name}` can be written as a negation"), negation(cx, value))
            };
            let applicability = if is_bool(value) { Applicability::Safe } else { Applicability::Unsafe };
            let description = format!("write `{replacement}`");
            cx.report(expr, message).fix(applicability, description, vec![replace(expr, replacement)]).emit();
        }
    }
}

/// The text of `!value`: `!ok`, `!(a < b)`, and `ok` for `!ok`.
fn negation(cx: &Context<'_>, value: SyntaxNode<'_>) -> String {
    let text = cx.text_of(value);
    match value.kind() {
        k if k == UNARY_EXPR && operator(value) == Some(BANG) => {
            value.first_child().map_or_else(|| format!("!{text}"), |inner| cx.text_of(inner).to_owned())
        }
        k if k == BINARY_EXPR => format!("!({text})"),
        _ => format!("!{text}"),
    }
}

/// The value of `true` or `false`.
fn literal(node: SyntaxNode<'_>) -> Option<bool> {
    match node.text() {
        b"true" if node.kind() == NAME => Some(true),
        b"false" if node.kind() == NAME => Some(false),
        _ => None,
    }
}

/// Whether an expression is a `bool` by its form: a comparison, `&&`, `||` or `!`.
fn is_bool(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let op = operator(expr);
    match expr.kind() {
        k if k == BINARY_EXPR => {
            op.is_some_and(|op| [EQ_EQ, BANG_EQ, LT, LT_EQ, GT, GT_EQ, AMP_AMP, PIPE_PIPE].contains(&op))
        }
        k if k == UNARY_EXPR => op == Some(BANG),
        _ => false,
    }
}
