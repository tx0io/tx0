use tx0_config::{Level, RuleInfo, Tier};
use tx0_cpp::kind::{BINARY_EXPR, LITERAL, PERCENT};
use tx0_rule::{Context, Rule};

use super::{as_written, info};
use crate::facts::constant;
use crate::scope::Scopes;
use crate::syntax::{operation, unparen};

/// `n % 1` is zero for every `n`; another divisor, often 2 or a size, was meant.
///
/// Reported is a remainder whose divisor is the literal 1, outside macro arguments and code
/// the parser had to recover around.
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
