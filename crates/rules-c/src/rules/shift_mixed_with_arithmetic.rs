use tx0_c::kind::{BINARY_EXPR, GT2, LT2, MINUS, PLUS};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;
use crate::scope::Scopes;
use crate::syntax::operation;

/// `x << 8 + y` is `x << (8 + y)`, since `+` and `-` bind tighter than `<<` and `>>`.
/// Code like this usually meant `(x << 8) + y`; parentheses say which.
pub(crate) struct ShiftMixedWithArithmetic(RuleInfo);

impl ShiftMixedWithArithmetic {
    pub(crate) fn new() -> Self {
        Self(info(
            "shift-mixed-with-arithmetic",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "a shift has an unparenthesized `+` or `-` as an operand, which binds tighter than the shift",
        ))
    }
}

impl Default for ShiftMixedWithArithmetic {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShiftMixedWithArithmetic {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        let found: Vec<_> = cx
            .nodes_of(BINARY_EXPR)
            .filter(|e| operation(*e).is_some_and(|o| o.op() == LT2 || o.op() == GT2))
            .collect();
        for expr in found {
            let Some(op) = operation(expr) else { continue };
            let mixed = [op.left, op.right].into_iter().any(|side| {
                side.kind() == BINARY_EXPR
                    && operation(side).is_some_and(|o| o.op() == PLUS || o.op() == MINUS)
            });
            if !mixed || !super::as_written(&scopes, expr) {
                continue;
            }
            let shift = String::from_utf8_lossy(op.operator.text()).into_owned();
            cx.report(expr, format!("`+` and `-` bind tighter than `{shift}` here"))
                .note("add parentheses to say which is meant")
                .emit();
        }
    }
}
