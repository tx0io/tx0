use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `pid = vfork();`: the child shares the parent's memory and stack until it calls
/// `execve` or `_exit`, and anything else it does, returning from the function, calling
/// `exit`, changing a variable, is undefined and corrupts the parent. POSIX removed
/// `vfork` in 2008; `fork` or `posix_spawn` do the job safely.
pub(crate) struct VforkCall(RuleInfo);

impl VforkCall {
    pub(crate) fn new() -> Self {
        Self(info(
            "vfork-call",
            Tier::Recommended,
            Level::Warning,
            &["security", "cwe-662"],
            "a process is created with `vfork`, whose child shares the parent's memory",
        ))
    }
}

impl Default for VforkCall {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for VforkCall {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["vfork"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        if !library_function(&scopes, b"vfork") {
            return;
        }
        for call in Calls::named(cx, &[b"vfork"]) {
            if call.arguments().is_none_or(|a| !a.is_empty()) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(
                call.callee,
                "the child of `vfork` runs in the parent's memory until it calls `exec` or `_exit`",
            )
            .note("anything else the child does is undefined; use `fork` or `posix_spawn`")
            .emit();
        }
    }
}
