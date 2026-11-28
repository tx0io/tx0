use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};
use tx0_sql::kind::CALL_EXPR;

use super::info;
use crate::syntax::{call_args, call_name};

/// `COALESCE(x)` returns `x`: with one argument there is no fallback, so a second argument
/// was probably forgotten.
pub(crate) struct CoalesceSingleArgument(RuleInfo);

impl CoalesceSingleArgument {
    pub(crate) fn new() -> Self {
        Self(info(
            "coalesce-single-argument",
            Tier::Default,
            Level::Error,
            &["bug"],
            "`COALESCE` is called with one argument, so it has no fallback",
        ))
    }
}

impl Default for CoalesceSingleArgument {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for CoalesceSingleArgument {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for call in cx.nodes_of(CALL_EXPR) {
            if call_name(call).as_deref() == Some("coalesce") && call_args(call).len() == 1 {
                super::report(cx, call, "`COALESCE` with one argument returns it unchanged").emit();
            }
        }
    }
}
