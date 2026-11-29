use tx0_c::kind::{BINARY_EXPR, LITERAL, PERCENT};
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `n % 1` is zero for every `n`; another divisor, often 2 or a size, was meant. The
/// expression looks like a real test, so the branch that depends on it is easy to miss
/// while it always goes the same way.
pub(crate) struct RemainderByOne(RuleInfo);

impl RemainderByOne {
    pub(crate) fn new() -> Self {
        Self(info(
            "remainder-by-one",
            Tier::Default,
            Level::Warning,
            &["bug"],
            "the remainder of a division by one is taken, which is always zero",
        ))
    }
}

impl Default for RemainderByOne {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for RemainderByOne {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[BINARY_EXPR])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for expr in cx.nodes_of(BINARY_EXPR) {
            let Some(op) = operation(expr).filter(|o| o.op() == PERCENT) else { continue };
            let divisor = unparen(op.right);
            if divisor.kind() != LITERAL || constant(divisor) != Some(1) || !as_written(&scopes, expr) {
                continue;
            }
            cx.report(expr, "the remainder of a division by 1 is always 0").emit();
        }
    }
}
