use crate::cxx::std_calls;
use tx0_config::{Level, RuleInfo, Tier};
use tx0_rule::{Context, Rule};

use super::info;

/// `std::bind` hides the call behind placeholders, copies its arguments in ways that surprise,
/// and resists inlining. A lambda shows the parameters and the call it makes.
pub(crate) struct StdBind(RuleInfo);

impl StdBind {
    pub(crate) fn new() -> Self {
        Self(info(
            "std-bind",
            Tier::Strict,
            Level::Note,
            &["style"],
            "a callable is built with `std::bind`, where a lambda says the same more plainly",
        ))
    }
}

impl Default for StdBind {
    fn default() -> Self {
        Self::new()
    }
}

impl Rule for StdBind {
    fn info(&self) -> &RuleInfo {
        &self.0
    }

    fn check(&self, cx: &mut Context<'_>) {
        for (call, _) in std_calls(cx, &["bind"]) {
            cx.report(call.call, "`std::bind` builds this callable").note("write a lambda instead").emit();
        }
    }
}
