use tx0_c::kind::{BINARY_EXPR, INT_LITERAL, LT2};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{int_literal, literal_token, operation, unparen};

/// `1 << 31`: the literal is a signed `int`, and shifting a one into its sign bit is
/// undefined behavior before C23 and gives a negative number that turns into
/// `0xffffffff80000000` when widened. `1u << 31` is what such code means.
///
/// The left operand must be an `int` literal without suffix, the count a constant less than
/// 32; larger counts are left to `shift-range`.
pub(crate) struct ShiftIntoSignBit(RuleInfo);

impl ShiftIntoSignBit {
    pub(crate) fn new() -> Self {
        Self(info(
            "shift-into-sign-bit",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a constant `int` is shifted left into or past its sign bit",
        ))
    }
}

impl Default for ShiftIntoSignBit {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for ShiftIntoSignBit {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == LT2) else { continue };
            let Some(token) = literal_token(unparen(op.left)).filter(|t| t.kind() == INT_LITERAL) else {
                continue;
            };
            let Some((value, long, unsigned)) = int_literal(token.text()) else { continue };
            if long || unsigned || value == 0 || value > u64::from(i32::MAX.unsigned_abs()) {
                continue;
            }
            let Some(count) = constant(op.right).filter(|c| (0..32).contains(c)) else { continue };
            if i128::from(value) << count <= i128::from(i32::MAX) || !as_written(&scopes, expr) {
                continue;
            }
            let literal = String::from_utf8_lossy(token.text()).into_owned();
            cx.report(expr, format!("`{literal} << {count}` shifts into the sign bit of an `int`"))
                .note(format!("write `{literal}u` to shift an unsigned value"))
                .emit();
        }
    }
}
