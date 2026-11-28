use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::{LITERAL, METHOD_CALL, NULL_KW};
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::{Call, asserted, recovered, unparen};

/// `x.equals(null)` is false for every `x` that keeps the contract of `equals`, and throws
/// when `x` is null itself, so it never tests what it seems to. `x == null` does.
///
/// Calls among the arguments of an assertion are left alone: tests check this very
/// contract with them. Some frameworks break the contract on purpose, with a placeholder
/// object that equals `null`, and test for it this way; so the rule is not in the default
/// tier.
pub(crate) struct EqualsNull(RuleInfo);

impl EqualsNull {
    pub(crate) fn new() -> Self {
        Self(info(
            "equals-null",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`equals` is called with `null`",
        ))
    }
}

impl Default for EqualsNull {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for EqualsNull {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[METHOD_CALL])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for expr in cx.nodes_of(METHOD_CALL) {
            let Some(call) = Call::of(expr) else { continue };
            if !call.named("equals") || call.receiver.is_none() || call.arg_count() != 1 {
                continue;
            }
            let Some(arg) = call.arguments().next().map(unparen) else { continue };
            let null = arg.kind() == LITERAL && arg.first_token().is_some_and(|t| t.kind() == NULL_KW);
            if !null || asserted(expr) || recovered(expr) {
                continue;
            }
            cx.report(expr, "`equals(null)` is always false, or throws if the receiver is null")
                .note("`== null` tests whether a reference is null")
                .emit();
        }
    }
}
