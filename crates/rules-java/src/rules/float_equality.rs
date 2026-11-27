use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, FLOAT_LITERAL, INT_LITERAL, LITERAL};
use tx0_rule::{Context, Rule};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{asserted, one_line, operation, same_tokens, unparen};
use crate::types::{type_of, unbox};

/// `total == 0.3` with a `double` is false even when `total` was computed as `0.1 + 0.2`:
/// most decimal fractions have no exact binary form, and each operation rounds. Comparing
/// with a tolerance, `Math.abs(total - 0.3) < 1e-9`, or computing in `BigDecimal` gives the
/// intended answer.
///
/// Reported are `==` and `!=` with a `float` or `double` operand, except comparisons with
/// the literal zero, which are exact for values that were set rather than computed, a
/// comparison of a value with itself, which tests for `NaN`, and comparisons in assertions.
pub(crate) struct FloatEquality(RuleInfo);

impl FloatEquality {
    pub(crate) fn new() -> Self {
        Self(info(
            "float-equality",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "floating-point values are compared with `==` or `!=`, which rounding makes unreliable",
        ))
    }
}

impl Default for FloatEquality {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FloatEquality {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let floating =
                |n: SyntaxNode<'_>| type_of(&scopes, n).is_some_and(crate::types::Type::is_floating);
            let numeric = |n: SyntaxNode<'_>| {
                type_of(&scopes, n).map(unbox).is_some_and(crate::types::Type::is_numeric)
            };
            if !(floating(op.left) && numeric(op.right) || floating(op.right) && numeric(op.left)) {
                continue;
            }
            if zero(op.left)
                || zero(op.right)
                || same_tokens(unparen(op.left), unparen(op.right))
                || asserted(expr)
            {
                continue;
            }
            let (left, right) = (one_line(cx, op.left), one_line(cx, op.right));
            cx.report(
                expr,
                format!("`{left} {} {right}` compares floating-point values exactly", op.operator),
            )
            .note("compare with a tolerance, or compute in `BigDecimal`")
            .emit();
        }
    }
}

/// Whether an expression is the literal zero, as `0`, `0.0` or `0f`.
fn zero(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    let Some(token) = expr.first_token().filter(|_| expr.kind() == LITERAL) else { return false };
    (token.kind() == FLOAT_LITERAL || token.kind() == INT_LITERAL)
        && token.text().iter().all(|b| matches!(b, b'0' | b'.' | b'f' | b'F' | b'd' | b'D' | b'l' | b'L'))
}
