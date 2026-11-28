use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{BINARY_EXPR, FIELD_ACCESS, LITERAL};
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::info;
use crate::scope::Scopes;
use crate::syntax::{Call, one_line, operation, unparen};
use crate::types::{type_of, unbox};

/// `n % 2 == 1` is false for every negative odd `n`: the remainder takes the sign of the
/// dividend, so `-3 % 2` is `-1`. `n % 2 != 0` tells odd numbers apart whatever their sign.
///
/// Reported for `int` and `long` dividends, except lengths, sizes, counts and absolute
/// values, which are never negative.
pub(crate) struct OddRemainder(RuleInfo);

impl OddRemainder {
    pub(crate) fn new() -> Self {
        Self(info(
            "odd-remainder",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "an odd check compares `% 2` with 1, which fails for negative numbers",
        ))
    }
}

impl Default for OddRemainder {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OddRemainder {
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
            let (remainder, one) =
                if literal(op.right, b"1") { (op.left, op.right) } else { (op.right, op.left) };
            if !literal(one, b"1") {
                continue;
            }
            let Some(rem) =
                operation(unparen(remainder)).filter(|r| r.operator == "%" && literal(r.right, b"2"))
            else {
                continue;
            };
            let integral = type_of(&scopes, rem.left)
                .map(unbox)
                .is_some_and(|t| t.is_int_like() || t == crate::types::Type::Long);
            if !integral || non_negative(rem.left) {
                continue;
            }
            let text = one_line(cx, expr);
            cx.report(expr, format!("`{text}` is false for negative odd numbers"))
                .note("the remainder of a negative number is negative; compare `% 2` with 0 instead")
                .emit();
        }
    }
}

fn literal(expr: SyntaxNode<'_>, text: &[u8]) -> bool {
    let expr = unparen(expr);
    expr.kind() == LITERAL && expr.text() == text
}

/// Whether an expression is a length, size, count or absolute value.
fn non_negative(expr: SyntaxNode<'_>) -> bool {
    let expr = unparen(expr);
    if expr.kind() == FIELD_ACCESS {
        return expr.last_token().is_some_and(|t| t.text() == b"length");
    }
    Call::of(expr).is_some_and(|c| {
        ["length", "size", "count", "abs", "getCount", "bitCount", "ordinal"].iter().any(|m| c.named(m))
    })
}
