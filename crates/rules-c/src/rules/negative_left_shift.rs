use tx0_c::kind::{BINARY_EXPR, LT2};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::operation;

/// `-1 << n`: shifting a negative value left is undefined behavior in C before C23. `~0u
/// << n`, or the mask computed in an unsigned type, is defined; a literal with the suffix
/// `u` is unsigned already and left alone. Compilers in practice give `-1 << n` the value
/// two's complement suggests, and much code relies on that, so this is a strict rule.
pub(crate) struct NegativeLeftShift(RuleInfo);

impl NegativeLeftShift {
    pub(crate) fn new() -> Self {
        Self(info(
            "negative-left-shift",
            Tier::Strict,
            Level::Warning,
            &["bug"],
            "a negative value is shifted left",
        ))
    }
}

impl Default for NegativeLeftShift {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for NegativeLeftShift {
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
            let Some(value) = constant(op.left).filter(|v| *v < 0) else { continue };
            // `-1UL << n` shifts an unsigned value, which is defined.
            let unsigned = op
                .left
                .descendants()
                .filter_map(crate::syntax::literal_token)
                .any(|t| crate::syntax::int_literal(t.text()).is_none_or(|(_, _, unsigned)| unsigned));
            if unsigned {
                continue;
            }
            if !as_written(&scopes, expr) {
                continue;
            }
            cx.report(op.left, format!("the negative value {value} is shifted left"))
                .note("shifting a negative value is undefined; shift an unsigned value instead")
                .emit();
        }
    }
}
