use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{ARG_LIST, ASSIGN_EXPR, BINARY_EXPR, CAST_EXPR, DECLARATOR, DIMS, PAREN_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::{Scopes, type_child};
use crate::syntax::{Call, one_line, operation, recovered};
use crate::types::{Type, declared_type, names_class, type_of, unbox};

/// `double ratio = done / total;` with two integers divides as integers and drops the
/// fraction before the result becomes a `double`, so the ratio is 0 or 1. Converting one
/// operand first, `(double) done / total`, keeps it.
///
/// Reported are divisions of two operands whose integral types are known, where the result
/// is converted to `float` or `double`: as the value of a variable or assignment of such a
/// type, in a cast to one, or as the argument of `Math.ceil`, `Math.floor`, `Math.round` or
/// `Math.rint`. A division of two literals that leaves no remainder is left alone.
pub(crate) struct IntegerDivision(RuleInfo);

impl IntegerDivision {
    pub(crate) fn new() -> Self {
        Self(info(
            "integer-division",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an integer division is converted to a floating-point number after the fraction is lost",
        ))
    }
}

impl Default for IntegerDivision {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for IntegerDivision {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "/" {
                continue;
            }
            let integral =
                |e| type_of(&scopes, e).map(unbox).is_some_and(|t| t.is_int_like() || t == Type::Long);
            if !integral(op.left)
                || !integral(op.right)
                || !floating_context(&scopes, expr)
                || recovered(expr)
            {
                continue;
            }
            if let (Some(a), Some(b)) = (literal(op.left), literal(op.right))
                && b != 0
                && a % b == 0
            {
                continue;
            }
            let text = one_line(cx, expr);
            cx.report(
                expr,
                format!("`{text}` divides integers, dropping the fraction before the conversion"),
            )
            .note("converting an operand first, as `(double) a / b`, keeps the fraction")
            .emit();
        }
    }
}

fn literal(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = crate::syntax::unparen(expr);
    let token = expr.first_token().filter(|t| t.kind() == tx0_java::kind::INT_LITERAL)?;
    (expr.kind() == tx0_java::kind::LITERAL)
        .then(|| crate::syntax::int_literal(token.text()).map(|(v, _)| v))?
}

/// Whether the value of an expression is converted to `float` or `double`.
fn floating_context(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let floating = |t: Option<Type>| t.map(unbox).is_some_and(Type::is_floating);
    let mut child = expr;
    while let Some(parent) = child.parent().filter(|p| p.kind() == PAREN_EXPR) {
        child = parent;
    }
    let Some(parent) = child.parent() else { return false };
    match parent.kind() {
        k if k == DECLARATOR => {
            parent.child(DIMS).is_none()
                && parent.parent().and_then(type_child).is_some_and(|t| floating(declared_type(scopes, t)))
        }
        k if k == ASSIGN_EXPR => operation(parent)
            .is_some_and(|op| op.operator == "=" && op.right == child && floating(type_of(scopes, op.left))),
        k if k == CAST_EXPR => parent.first_child().is_some_and(|t| floating(declared_type(scopes, t))),
        k if k == ARG_LIST => parent.parent().and_then(Call::of).is_some_and(|call| {
            (call.named("ceil") || call.named("floor") || call.named("round") || call.named("rint"))
                && call.arg_count() == 1
                && call.receiver.is_some_and(|r| names_class(scopes, r, "java.lang.Math"))
        }),
        _ => false,
    }
}
