use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `alloca(n)` grows the stack frame by `n` bytes and has no way to say that the stack is
/// full: a large or attacker-chosen size overruns the stack silently. `malloc` reports
/// failure, and a fixed-size array makes the size visible.
pub(crate) struct AllocaCall(RuleInfo);

impl AllocaCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "alloca-call",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-770"],
            "memory is taken from the stack with `alloca`, which cannot report failure",
        ))
    }
}

impl Default for AllocaCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for AllocaCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["alloca"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"alloca"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.callee, "`alloca` cannot report that the stack is exhausted")
                .note("a size that is large or comes from input overruns the stack; use `malloc`")
                .emit();
        }
    }
}
