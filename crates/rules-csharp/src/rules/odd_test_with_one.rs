use tx0_config::{Level, RuleInfo, Tier};
use tx0_csharp::kind::BINARY_EXPR;
use tx0_rule::{Context, Rule};

use crate::syntax::{int_value, one_line, operation, unparen};
use crate::types::type_of;

use super::info;

/// The remainder of a negative number is negative in C#: `-3 % 2` is `-1`. A test for odd
/// numbers written as `x % 2 == 1` is therefore false for negative odd values; `x % 2 != 0`
/// works for both signs. Operands whose declared type is unsigned are left alone.
pub(crate) struct OddTestWithOne(RuleInfo);

impl OddTestWithOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "odd-test-with-one",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a remainder by 2 is compared with 1, which is false for negative odd numbers",
        ))
    }
}

impl Default for OddTestWithOne {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for OddTestWithOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        if !crate::syntax::text_has(cx, &["% 2"]) {
            return;
        }
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr) else { continue };
            if op.operator != "==" && op.operator != "!=" {
                continue;
            }
            let (rem, one) =
                if int_value(op.right) == Some(1) { (op.left, op.right) } else { (op.right, op.left) };
            if int_value(one) != Some(1) {
                continue;
            }
            let Some(inner) = operation(unparen(rem)) else { continue };
            if inner.operator != "%" || int_value(inner.right) != Some(2) {
                continue;
            }
            if type_of(inner.left).is_some_and(|t| t.starts_with('u') || t == "byte" || t == "char") {
                continue;
            }
            let shown = one_line(cx, expr);
            cx.report(expr, format!("`{shown}` misses negative odd numbers"))
                .note("compare the remainder with 0")
                .emit();
        }
    }
}
