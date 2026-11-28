use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

/// `signal(SIGINT, on_interrupt)`: whether the handler stays installed after it runs,
/// whether the signal is blocked while it runs and whether interrupted calls restart
/// differ between systems. `sigaction` says each of these.
pub(crate) struct SignalFunction(RuleInfo);

impl SignalFunction {
    pub(crate) fn new() -> Self {
        Self(info(
            "signal-function",
            Tier::Strict,
            Level::Warning,
            &["smell"],
            "a signal handler is installed with `signal`, whose behaviour differs between systems",
        ))
    }
}

impl Default for SignalFunction {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for SignalFunction {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"signal") {
            return;
        }
        for call in Calls::named(cx, &[b"signal"]) {
            if call.arguments().is_none_or(|a| a.len() != 2) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.callee, "`signal` installs a handler whose behaviour differs between systems")
                .note("use `sigaction`")
                .emit();
        }
    }
}
