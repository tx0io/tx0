use tx0_config::{Level, RuleInfo, Tier};
use tx0_java::kind::SUPER_EXPR;
use tx0_rule::{Context, Rule, Triggers};

use super::info;
use crate::syntax::calls_named;

/// `resource.finalize()` called by hand runs the finalizer while the object is still in
/// use, and the collector runs it again later: whatever it releases is released twice.
///
/// `super.finalize()` from a finalizer is the expected call and is left alone.
pub(crate) struct FinalizeCall(RuleInfo);

impl FinalizeCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "finalize-call",
            Tier::Recommended,
            Level::Warning,
            &["bug"],
            "`finalize()` is called explicitly",
        ))
    }
}

impl Default for FinalizeCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for FinalizeCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_java::kind::METHOD_CALL]).tokens(&["finalize"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (expr, call) in calls_named(cx, &["finalize"]) {
            if !call.named("finalize")
                || call.arg_count() != 0
                || call.receiver.is_some_and(|r| r.kind() == SUPER_EXPR)
            {
                continue;
            }
            cx.report(expr, "`finalize()` is called explicitly")
                .note("the collector calls it again later, so it runs twice")
                .emit();
        }
    }
}
