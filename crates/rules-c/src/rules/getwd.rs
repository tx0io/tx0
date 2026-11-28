use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule, Triggers};

use super::{as_written, info, library_function};
use crate::facts::Calls;
use crate::scope::Scopes;

/// `getwd(buf)` writes the current directory into a buffer whose size it does not know,
/// and a deep enough directory overruns it. `getcwd` takes the size.
pub(crate) struct Getwd(RuleInfo);

impl Getwd {
    pub(crate) fn new() -> Self {
        Self(info("getwd", Tier::Default, Level::Warning, &["security", "cwe-242"], "`getwd` is called"))
    }
}

impl Default for Getwd {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for Getwd {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn triggers(&self) -> Triggers {
        Triggers::nodes(&[tx0_c::kind::CALL_EXPR]).tokens(&["getwd"])
    }

    fn check(&self, cx: &mut Context<'_>) {
        let scopes = Scopes::of(cx);
        for call in Calls::named(cx, &[b"getwd"]) {
            if !library_function(&scopes, call.name()) || !as_written(&scopes, call.node) {
                continue;
            }
            cx.report(call.callee, "`getwd` cannot know the size of the buffer it fills")
                .note("use `getcwd` with the size of the buffer")
                .emit();
        }
    }
}
