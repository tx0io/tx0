use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, INT_LITERAL, LITERAL, MINUS, PREFIX_EXPR};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, operation, recovered, unparen};
use crate::types::{Type, type_of};

/// `a.compareTo(b) == 1` assumes a result that `compareTo` does not promise: it returns
/// some negative number, zero or some positive number, and many implementations, such as
/// that of `String`, return other values than -1 and 1. `> 0` and `< 0` test the order.
///
/// Reported are comparisons with `==` and `!=` of the result of `compareTo` with one
/// argument, or `compare` with two, against 1 or -1. `BigInteger` and `BigDecimal` promise
/// exactly -1, 0 and 1, so calls on values whose type is known to be one of them, or that
/// are computed from one by a chain of calls, are left alone.
pub(crate) struct CompareToConstant(RuleInfo);

impl CompareToConstant {
    pub(crate) fn new() -> Self {
        Self(info(
            "compare-to-constant",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "the result of `compareTo` or `compare` is compared with 1 or -1",
        ))
    }
}

impl Default for CompareToConstant {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CompareToConstant {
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
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (left, right) = (unparen(op.left), unparen(op.right));
            let (call, constant) = if unit(right).is_some() { (left, right) } else { (right, left) };
            let Some(value) = unit(constant) else { continue };
            let Some(parts) = Call::of(call) else { continue };
            let comparison = (parts.named("compareTo") && parts.arg_count() == 1 && parts.receiver.is_some())
                || (parts.named("compare") && parts.arg_count() == 2);
            if !comparison || recovered(expr) || exact_order(&scopes, parts) {
                continue;
            }
            let name = String::from_utf8_lossy(parts.name.text()).into_owned();
            let sign = if value > 0 { "> 0" } else { "< 0" };
            let text = one_line(cx, expr);
            cx.report(expr, format!("`{text}` assumes `{name}` returns exactly {value}"))
                .note(format!(
                    "`{name}` may return any {} number; `{sign}` tests the order",
                    if value > 0 { "positive" } else { "negative" }
                ))
                .emit();
        }
    }
}

/// 1 or -1, if the expression is that literal.
fn unit(expr: SyntaxNode<'_>) -> Option<i64> {
    let expr = unparen(expr);
    let (negative, literal) =
        if expr.kind() == PREFIX_EXPR && expr.first_token().is_some_and(|t| t.kind() == MINUS) {
            (true, unparen(expr.first_child()?))
        } else {
            (false, expr)
        };
    if literal.kind() != LITERAL {
        return None;
    }
    let token = literal.first_token().filter(|t| t.kind() == INT_LITERAL)?;
    (token.text() == b"1").then_some(if negative { -1 } else { 1 })
}

/// Whether a `compareTo` is called on a `BigInteger` or `BigDecimal`, or on a chain of calls
/// that starts with one, as `a.subtract(b).abs().compareTo(c)`.
fn exact_order(scopes: &Scopes<'_>, call: Call<'_>) -> bool {
    let mut receiver = call.receiver;
    while let Some(node) = receiver.map(unparen) {
        if matches!(type_of(scopes, node), Some(Type::Class("java.math.BigInteger" | "java.math.BigDecimal")))
        {
            return true;
        }
        receiver = Call::of(node).and_then(|c| c.receiver);
    }
    false
}
