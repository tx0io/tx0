use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule, Triggers};
use tx0_syntax::SyntaxNode;

use super::facts::{element_type, int_value};
use super::info;
use crate::scope::Scopes;
use crate::syntax::{one_line, operation, recovered, unparen};
use crate::types::{Type, type_of};

/// A `byte` holds -128 to 127, so `b == 0xFF` is always false: the byte read as 255 is -1
/// once promoted to `int`. Likewise a `char` is never negative and a `short` never exceeds
/// 32767. A comparison with a constant outside the range of the other operand's type has
/// the same result for every value, which the language specification's ranges of the
/// integral types make certain.
///
/// Reported is a comparison of a `byte`, `short` or `char` variable or array element with
/// an integer literal outside the range of that type.
pub(crate) struct OutOfRangeComparison(RuleInfo);

impl OutOfRangeComparison {
    pub(crate) fn new() -> Self {
        Self(info(
            "out-of-range-comparison",
            Tier::Default,
            Level::Error,
            &["bug"],
            "a byte, short or char is compared with a constant outside its range, so the result never changes",
        ))
    }
}

impl Default for OutOfRangeComparison {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OutOfRangeComparison {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let mut found = Vec::new();
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if !matches!(op.operator, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                continue;
            }
            for (value, constant) in [(op.left, op.right), (op.right, op.left)] {
                let Some(constant) = int_value(constant) else { continue };
                let Some((name, low, high)) = range(&scopes, value) else { continue };
                if (constant < low || constant > high) && !recovered(expr) {
                    found.push((
                        expr,
                        format!("a `{name}` runs from {low} to {high}, so `{{}}` never changes"),
                    ));
                }
            }
        }
        for (expr, message) in found {
            let text = one_line(cx, expr);
            cx.report(expr, message.replace("{}", &text)).emit();
        }
    }
}

/// The name and range of the type of a `byte`, `short` or `char` operand.
fn range(scopes: &Scopes<'_>, expr: SyntaxNode<'_>) -> Option<(&'static str, i64, i64)> {
    let expr = unparen(expr);
    let ty = if expr.kind() == tx0_java::kind::ARRAY_ACCESS {
        element_type(scopes, expr)
    } else if expr.kind() == tx0_java::kind::NAME_REF || expr.kind() == tx0_java::kind::FIELD_ACCESS {
        type_of(scopes, expr)
    } else {
        None
    }?;
    match ty {
        Type::Byte => Some(("byte", -128, 127)),
        Type::Short => Some(("short", -32768, 32767)),
        Type::Char => Some(("char", 0, 65535)),
        _ => None,
    }
}
