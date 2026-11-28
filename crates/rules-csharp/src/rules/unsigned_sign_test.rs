use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{asserted, int_value, one_line, operation};
use crate::types::type_of;

use super::info;

/// A variable of type `uint`, `ulong`, `ushort`, `byte` or `nuint` is never below zero, so
/// `x < 0` is always false and `x >= 0` always true. Such a test usually guards against a
/// value that was meant to be signed, or an underflow that has already wrapped around.
pub(crate) struct UnsignedSignTest(RuleInfo);

impl UnsignedSignTest {
    pub(crate) fn new() -> Self {
        Self(info(
            "unsigned-sign-test",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "an unsigned value is tested for being negative or non-negative, which has a fixed answer",
        ))
    }
}

impl Default for UnsignedSignTest {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for UnsignedSignTest {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["uint", "ulong", "ushort", "byte", "nuint", "UInt"]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            let (value, answer) = match op.operator {
                "<" if int_value(op.right) == Some(0) => (op.left, false),
                ">=" if int_value(op.right) == Some(0) => (op.left, true),
                ">" if int_value(op.left) == Some(0) => (op.right, false),
                "<=" if int_value(op.left) == Some(0) => (op.right, true),
                _ => continue,
            };
            let Some(ty) = type_of(value) else { continue };
            if asserted(expr) {
                continue;
            }
            if !matches!(ty.as_str(), "uint" | "ulong" | "ushort" | "byte" | "nuint" | "UInt32" | "UInt64") {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` is always {answer}, as the `{ty}` is never negative")).emit();
        }
    }
}
