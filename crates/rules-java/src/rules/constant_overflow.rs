use tx0_config::{Level, RuleInfo, Tier};
use tx0_diagnostics::{Applicability, Edit, Span};
use tx0_java::kind::{
    ASSIGN_EXPR, BINARY_EXPR, CAST_EXPR, DECLARATOR, INT_LITERAL, LITERAL, METHOD_DECL, MINUS, PAREN_EXPR,
    PREFIX_EXPR, RETURN_STMT,
};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::{SyntaxNode, SyntaxToken};

use super::info;
use crate::scope::{Scopes, type_child};
use crate::syntax::{int_literal, is_body, one_line, operation, recovered, unparen};
use crate::types::{Type, declared_type, type_of, unbox};

/// `long year = 1000 * 60 * 60 * 24 * 365;` is 1471228928, not 31536000000: the product of
/// `int` literals is computed as an `int` and overflows before it is widened. Writing the
/// first factor as a `long`, `1000L`, makes the whole product a `long`.
///
/// Reported are sums, differences and products of `int` literals whose value does not fit
/// in an `int`, where the result becomes a `long`, `float` or `double`: as the value of a
/// variable or assignment of such a type, in a cast to one, returned from a method that
/// returns one, or as an operand next to one. An overflowing constant that stays an `int`,
/// as in hash functions, is left alone. The fix makes the first literal a `long`, which
/// changes the value, so it is offered as unsafe.
pub(crate) struct ConstantOverflow(RuleInfo);

impl ConstantOverflow {
    pub(crate) fn new() -> Self {
        Self(info(
            "constant-overflow",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "arithmetic on `int` constants overflows before the result is widened",
        ))
    }
}

impl Default for ConstantOverflow {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ConstantOverflow {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            // Only the outermost arithmetic on literals counts.
            let mut outer = expr;
            while let Some(parent) = outer.parent().filter(|p| p.kind() == PAREN_EXPR || negated(*p)) {
                outer = parent;
            }
            if outer.parent().is_some_and(|p| p.kind() == BINARY_EXPR && value(p, 0).is_some()) {
                continue;
            }
            let Some(result) = value(outer, 0) else { continue };
            if !result.overflowed || !widened(&scopes, outer) || recovered(expr) {
                continue;
            }
            let text = one_line(cx, expr);
            let mut report = cx
                .report(expr, format!("`{text}` overflows `int` before it is widened"))
                .note(format!("the result is {}, as the arithmetic is done in `int`", result.wrapped));
            if let Some(first) = result.first {
                let end = first.text_range().end;
                report = report.fix(
                    Applicability::Unsafe,
                    "compute in `long`",
                    vec![Edit { span: Span::new(end, end), replacement: "L".to_owned() }],
                );
            }
            report.emit();
        }
    }
}

fn negated(node: SyntaxNode<'_>) -> bool {
    node.kind() == PREFIX_EXPR && node.first_token().is_some_and(|t| t.kind() == MINUS)
}

/// The value of an `int` constant expression of literals, `+`, `-` and `*`.
struct Value<'a> {
    /// The value as Java computes it, wrapped to 32 bits.
    wrapped: i32,
    /// Whether a step overflowed.
    overflowed: bool,
    /// The leftmost literal.
    first: Option<SyntaxToken<'a>>,
}

const DEPTH: u32 = 64;

fn value(expr: SyntaxNode<'_>, depth: u32) -> Option<Value<'_>> {
    if depth > DEPTH {
        return None;
    }
    let expr = unparen(expr);
    match expr.kind() {
        k if k == LITERAL => {
            let token = expr.first_token().filter(|t| t.kind() == INT_LITERAL)?;
            let (v, long) = int_literal(token.text())?;
            if long {
                return None;
            }
            Some(Value { wrapped: i32::try_from(v).ok()?, overflowed: false, first: Some(token) })
        }
        k if k == PREFIX_EXPR && negated(expr) => {
            let inner = value(expr.first_child()?, depth + 1)?;
            let (v, o) = inner.wrapped.overflowing_neg();
            Some(Value { wrapped: v, overflowed: inner.overflowed || o, first: inner.first })
        }
        k if k == BINARY_EXPR => {
            let op = operation(expr)?;
            let (left, right) = (value(op.left, depth + 1)?, value(op.right, depth + 1)?);
            let (v, o) = match op.operator {
                "+" => left.wrapped.overflowing_add(right.wrapped),
                "-" => left.wrapped.overflowing_sub(right.wrapped),
                "*" => left.wrapped.overflowing_mul(right.wrapped),
                _ => return None,
            };
            Some(Value {
                wrapped: v,
                overflowed: left.overflowed || right.overflowed || o,
                first: left.first,
            })
        }
        _ => None,
    }
}

/// Whether the value of an `int` expression is converted to a `long`, `float` or `double`.
fn widened(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> bool {
    let wide =
        |t: Option<Type>| t.map(unbox).is_some_and(|t| matches!(t, Type::Long | Type::Float | Type::Double));
    let mut child = expr;
    while let Some(parent) = child.parent().filter(|p| p.kind() == PAREN_EXPR) {
        child = parent;
    }
    let Some(parent) = child.parent() else { return false };
    match parent.kind() {
        k if k == DECLARATOR => {
            let holder = parent.parent();
            holder.and_then(type_child).is_some_and(|t| wide(declared_type(scopes, t)))
                && parent.child(tx0_java::kind::DIMS).is_none()
        }
        k if k == ASSIGN_EXPR => {
            operation(parent).is_some_and(|op| op.operator == "=" && op.right == child)
                && wide(type_of(scopes, parent.first_child().expect("an assignment has a target")))
        }
        k if k == CAST_EXPR => parent.first_child().is_some_and(|t| wide(declared_type(scopes, t))),
        k if k == BINARY_EXPR => operation(parent).is_some_and(|op| {
            let other = if op.left == child { op.right } else { op.left };
            matches!(op.operator, "+" | "-" | "*" | "/" | "%") && wide(type_of(scopes, other))
        }),
        k if k == RETURN_STMT => {
            let method = parent.ancestors().find(|a| a.kind() == METHOD_DECL || is_body(*a));
            method
                .filter(|m| m.kind() == METHOD_DECL)
                .and_then(type_child)
                .is_some_and(|t| wide(declared_type(scopes, t)))
        }
        _ => false,
    }
}
